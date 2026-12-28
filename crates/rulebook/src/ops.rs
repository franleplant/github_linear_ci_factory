use crate::stops::{self, Stop};
use crate::*;
use ::rules::rulebook::{self as rule, Agreeing, Not};
use kernel::op::RefusalCode;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) const MOST: usize = 500;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

/// A rule in force, with what stands behind it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RuleOut {
    #[serde(flatten)]
    pub rule: Rule,
    pub reads: Reads,
    /// Whoever can change it is asked to say why it is there, or to end it: it came without a reason,
    /// or the person who agreed to it is gone.
    pub to_confirm: bool,
    pub can_change: bool,
    /// What was asked about it, the latest last.
    pub questions: Vec<Question>,
    /// Whom it stopped from what, as far as you may see that, the latest first.
    pub stopped: Vec<Stop>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProposalOut {
    #[serde(flatten)]
    pub proposal: Proposal,
    /// How it would read.
    pub reads: Reads,
    /// How the rule that it changes reads now.
    pub now: Option<Reads>,
    /// The rule it changes is not the one it was written for any more, so nobody can agree to it
    /// before its text is brought up to date.
    pub out_of_date: bool,
    pub can_agree: bool,
}

pub fn rule_out(v: &View, r: Rule) -> Result<Option<RuleOut>, Fault> {
    let kind = r.id.split(':').next().unwrap_or_default();
    let Some(kind) = v.service::<Kinds>()?.0.iter().find(|k| k.name == kind) else { return Ok(None) };
    let Some(last) = r.last().filter(|s| !s.removed) else { return Ok(None) };
    let is_here = v.get::<Member>(&last.agreed_by)?.is_some_and(|m| m.active);
    Ok(Some(RuleOut {
        reads: (kind.now)(v, &r)?,
        to_confirm: last.reason.is_none() || !is_here,
        can_change: may_change(v, Some(&r.id), &r.place)?,
        questions: v.list::<Question>(&(&r.id,), None, MOST)?.items,
        stopped: stops::of(v, &r.id)?,
        rule: r,
    }))
}
pub fn proposal_out(v: &View, p: Proposal) -> Result<ProposalOut, Fault> {
    let kind = Kinds::of(v, &p.op)?;
    let rule = p.rule.as_ref().map(|r| v.get::<Rule>(r)).transpose()?.flatten();
    // What it names can be gone by now. Then there is nothing left to agree to.
    let reads = match (kind.about)(v, &p.op, &p.input) {
        Ok(a) => Some(a.reads),
        Err(Fault::Refused(_)) => None,
        Err(e) => return Err(e),
    };
    let in_force = rule.as_ref().and_then(Rule::in_force);
    let out_of_date = p.state == ProposalState::Open && (reads.is_none() || in_force != p.written_for);
    Ok(ProposalOut {
        now: rule.filter(|r| r.in_force().is_some()).map(|r| (kind.now)(v, &r)).transpose()?,
        reads: reads.unwrap_or_default(),
        out_of_date,
        can_agree: p.state == ProposalState::Open && !out_of_date && may_change(v, p.rule.as_ref(), &p.place)?,
        proposal: p,
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RulesIn {
    /// Only those that count here, such as `repo:k3f9a`. All that you can see, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RulesOut {
    /// Rules that are proposed and bind nobody yet, the latest first.
    pub proposed: Vec<ProposalOut>,
    /// Rules in force, those that need someone to confirm them first.
    pub rules: Vec<RuleOut>,
    /// Rules that come with Plumbline and hold everywhere. They are not set by anyone, and cannot be changed.
    pub built_in: Vec<crate::BuiltInRule>,
}
operation!(List: RulesIn => RulesOut, "rules.list", "Rules", "The rules that people set for organizations, teams and repositories, each in plain words with its reason, who proposed it and which person agreed. Also the rules that are proposed and bind nobody yet, and those that come with Plumbline.");
impl Query for List {
    fn run(v: &View, i: RulesIn) -> Result<RulesOut, Fault> {
        let is_there = |place: &Scope| i.place.as_ref().is_none_or(|p| p == place);
        let mut proposed = Vec::new();
        for p in v.by::<Proposal>("state", &(true,), None, MOST)?.items {
            if is_there(&p.place) {
                proposed.push(proposal_out(v, p)?);
            }
        }
        let mut rules = Vec::new();
        for r in v.list::<Rule>(&(), None, usize::MAX)?.items {
            if is_there(&r.place) {
                rules.extend(rule_out(v, r)?);
            }
        }
        rules.sort_by_key(|r| !r.to_confirm);
        Ok(RulesOut { proposed, rules, built_in: crate::built_in::all() })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichRule {
    /// Such as `branch_rule:k3f9a`, or the identifier of a proposal.
    pub rule: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RuleOrProposal {
    pub rule: Option<RuleOut>,
    pub proposal: Option<ProposalOut>,
}
operation!(Get: WhichRule => RuleOrProposal, "rules.get", "One rule", "A rule or a proposed rule: what it says, why, who proposed it, which person agreed, and what was asked about it.");
impl Query for Get {
    fn run(v: &View, i: WhichRule) -> Result<RuleOrProposal, Fault> {
        let rule = v.get::<Rule>(&i.rule)?.map(|r| rule_out(v, r)).transpose()?.flatten();
        let proposal = v.get::<Proposal>(&i.rule)?.map(|p| proposal_out(v, p)).transpose()?;
        if rule.is_none() && proposal.is_none() {
            return Err(Fault::not_found("such rule"));
        }
        Ok(RuleOrProposal { rule, proposal })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProposeIn {
    /// The operation that sets or ends such a rule, such as `code.set_rule`.
    pub op: String,
    /// What that operation takes. The reason is given beside it.
    pub input: Value,
    /// What the rule is for, in words that whoever it stops can understand.
    pub reason: String,
}
fn with_reason(input: &Value, reason: &str) -> Result<Value, Fault> {
    let mut input = input.clone();
    let Some(all) = input.as_object_mut() else { return Err(Fault::invalid("Give what the operation takes.")) };
    all.insert("reason".into(), reason.into());
    Ok(input)
}
fn in_force(v: &View, rule: Option<&String>) -> Result<Option<u64>, Fault> {
    Ok(rule.map(|r| v.get::<Rule>(r)).transpose()?.flatten().and_then(|r| r.in_force()))
}
operation!(Propose: ProposeIn => ProposalOut, "rules.propose", "Propose a rule", "Proposes a new rule, or a change to one, stricter or looser. It binds nobody until a person who may set that rule agrees to exactly this text. Until then the rule in force stays as it is.");
impl Command for Propose {
    fn run(tx: &mut Tx, i: ProposeIn) -> Result<ProposalOut, Fault> {
        let reason = reason(&i.reason)?;
        let input = with_reason(&i.input, &reason)?;
        let about = (Kinds::of(tx, &i.op)?.about)(tx, &i.op, &input)?;
        may_propose(tx, &about.place)?;
        let p = Proposal {
            id: tx.new_id(),
            place: about.place,
            version: 1,
            op: i.op,
            input,
            reason,
            written_for: in_force(tx, about.rule.as_ref())?,
            rule: about.rule,
            by: tx.actor().author(),
            at: tx.now(),
            state: ProposalState::Open,
            closed: None,
        };
        put(tx, &p, &RuleProposed { proposal: p.id.clone(), version: p.version })?;
        proposal_out(tx, p)
    }
}
/// Whoever works in a place can propose rules for it. Everyone in an organization works there.
fn may_propose(tx: &Tx, place: &Scope) -> Result<(), Fault> {
    tx.require(place, if *place == Scope::org() { Level::Read } else { Level::Write })
}
fn put(tx: &mut Tx, p: &Proposal, e: &impl EventType) -> Result<(), Fault> {
    tx.as_system("who may propose or close it was just checked, and it binds nobody", |tx| {
        tx.put(p)?;
        tx.emit(&p.place, &p.subject(), e)
    })
}
fn open(v: &View, id: &str) -> Result<Proposal, Fault> {
    let p = v.get::<Proposal>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such proposal"))?;
    if p.state != ProposalState::Open {
        return Err(closed(p.state));
    }
    Ok(p)
}
fn closed(state: ProposalState) -> Fault {
    Fault::conflict(match state {
        ProposalState::Dropped => {
            "This proposal was dropped, because it was taken back or the rule that it would change is another one by now. Propose it again if it is still needed."
        }
        _ => "This proposal was agreed to or declined already. Propose the rule again if it is still needed.",
    })
}
/// Whoever wrote a proposal for a rule meant the one that was there. Once it is another, or gone, there is
/// nothing left to agree to (LIFE-9).
pub(crate) fn drop_others(tx: &mut Tx, r: &Rule) -> Result<(), Fault> {
    let now = r.in_force();
    let why = if now.is_some() {
        "The rule that this would change was changed."
    } else {
        "The rule that this would change ended."
    };
    let all = tx.as_system("closes proposals that can no longer be agreed to, and shows none", |v| {
        Ok(v.by::<Proposal>("rule", &(&r.id,), None, usize::MAX)?.items)
    })?;
    for mut p in all.into_iter().filter(|p| p.state == ProposalState::Open && p.written_for != now) {
        close(tx, &mut p, ProposalState::Dropped, why.into())?;
    }
    Ok(())
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AmendIn {
    pub proposal: String,
    /// All of what the operation takes, as it should be now.
    pub input: Value,
    pub reason: String,
}
operation!(Amend: AmendIn => ProposalOut, "rules.amend", "Change a proposed rule", "Changes the text of a proposal that is open. Whoever looks at it has to look again.");
impl Command for Amend {
    fn run(tx: &mut Tx, i: AmendIn) -> Result<ProposalOut, Fault> {
        let mut p = open(tx, &i.proposal)?;
        p.reason = reason(&i.reason)?;
        p.input = with_reason(&i.input, &p.reason)?;
        let about = (Kinds::of(tx, &p.op)?.about)(tx, &p.op, &p.input)?;
        if about.place != p.place || about.rule != p.rule {
            return Err(Fault::invalid("This would be about another rule. Propose that one by itself."));
        }
        may_propose(tx, &p.place)?;
        p.version += 1;
        // Whoever wrote the text last stands behind it.
        p.by = tx.actor().author();
        put(tx, &p, &RuleProposed { proposal: p.id.clone(), version: p.version })?;
        proposal_out(tx, p)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgreeIn {
    pub proposal: String,
    /// The version of the text that you read.
    pub version: u64,
}
operation!(Agree: AgreeIn => RuleOut, "rules.agree", "Agree to a proposed rule", "Makes a proposed rule count from now on, exactly as you read it. Refused if its text changed since, or the rule that it changes did.", NEEDS_PERSON);
impl Command for Agree {
    fn run(tx: &mut Tx, i: AgreeIn) -> Result<RuleOut, Fault> {
        let found = tx.get::<Proposal>(&i.proposal)?;
        let mut p = found.ok_or_else(|| Fault::not_found("such proposal"))?;
        allow(tx, p.rule.as_ref(), &p.place)?;
        rule::agrees(Agreeing {
            in_person: tx.actor().in_person,
            may_change: may_change(tx, p.rule.as_ref(), &p.place)?,
            open: p.state == ProposalState::Open,
            shown: i.version,
            text: p.version,
            written_for: p.written_for,
            in_force: in_force(tx, p.rule.as_ref())?,
        })
        .map_err(|not| match not {
            Not::MayNot => Fault::refuse(RefusalCode::Forbidden, "Only a person who manages this place can agree to a rule for it."),
            Not::NeedsPerson => Fault::needs_person(),
            Not::Closed => closed(p.state),
            Not::OtherText => Fault::conflict("The text changed since you read it. Read it again."),
            Not::OtherRule => Fault::conflict("The rule that this would change is not the same any more. The proposal has to be brought up to date first."),
        })?;
        let set = Kinds::of(tx, &p.op)?.set;
        // First, or setting the rule would drop it with the others that were written for the earlier one.
        close(tx, &mut p, ProposalState::Agreed, String::new())?;
        let id = set(tx, &p.op, p.input.clone())?;
        let mut r =
            tx.get::<Rule>(&id)?.ok_or_else(|| Fault::Broken(format!("rulebook: {} says nothing about {id}", p.op)))?;
        if let Some(s) = r.steps.last_mut() {
            s.proposed_by = p.by.clone();
        }
        tx.as_system("whoever agreed may set it, and that was just checked", |tx| tx.put(&r))?;
        p.rule = Some(id);
        if r.in_force().is_none() {
            p.state = ProposalState::CarriedOut;
        }
        tx.as_system("whoever agreed may close it, and that was just checked", |tx| tx.put(&p))?;
        let ended = RuleOut {
            reads: Reads::default(),
            to_confirm: false,
            can_change: true,
            stopped: Vec::new(),
            questions: vec![],
            rule: r.clone(),
        };
        Ok(rule_out(tx, r)?.unwrap_or(ended))
    }
}
fn close(tx: &mut Tx, p: &mut Proposal, state: ProposalState, reason: String) -> Result<(), Fault> {
    p.state = state;
    p.closed = Some(Closed { by: tx.actor().author(), at: tx.now(), reason });
    put(tx, p, &ProposalClosed { proposal: p.id.clone(), agreed: state == ProposalState::Agreed })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeclineIn {
    pub proposal: String,
    /// Why not, for whoever proposed it.
    pub reason: String,
}
operation!(Decline: DeclineIn => ProposalOut, "rules.decline", "Decline a proposed rule", "Closes a proposal without making it a rule, with a reason. Whoever proposed it can take it back in the same way.");
impl Command for Decline {
    fn run(tx: &mut Tx, i: DeclineIn) -> Result<ProposalOut, Fault> {
        let mut p = open(tx, &i.proposal)?;
        let own = p.by.member == tx.actor().member;
        if !own {
            allow(tx, p.rule.as_ref(), &p.place)?;
        }
        let why = reason(&i.reason)?;
        close(tx, &mut p, if own { ProposalState::Dropped } else { ProposalState::Declined }, why)?;
        proposal_out(tx, p)
    }
}

fn standing(v: &View, id: &str) -> Result<Rule, Fault> {
    let r = v.get::<Rule>(&id.to_owned())?.filter(|r| r.in_force().is_some());
    r.ok_or_else(|| Fault::not_found("such rule"))
}
fn shown(v: &View, r: Rule) -> Result<RuleOut, Fault> {
    rule_out(v, r)?.ok_or_else(|| Fault::not_found("such rule"))
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConfirmIn {
    pub rule: String,
    /// Why it is there. The reason it had, if left out.
    #[serde(default)]
    pub reason: Option<String>,
}
operation!(Confirm: ConfirmIn => RuleOut, "rules.confirm", "Confirm a rule", "Says that a rule should stay as it is, and that you stand behind it from now on. For rules whose person is gone, and those that were brought in without a reason.", NEEDS_PERSON);
impl Command for Confirm {
    fn run(tx: &mut Tx, i: ConfirmIn) -> Result<RuleOut, Fault> {
        let mut r = standing(tx, &i.rule)?;
        allow(tx, Some(&r.id), &r.place)?;
        let Some(last) = r.last().cloned() else { return Err(Fault::not_found("such rule")) };
        let why = i.reason.or(last.reason.clone()).unwrap_or_default();
        let step = Step { reason: Some(reason(&why)?), agreed_by: tx.actor().member.clone(), at: tx.now(), ..last };
        let version = step.version;
        r.steps.push(step);
        let e = RuleChanged { rule: r.id.clone(), version, ended: false };
        tx.as_system("who may change it was just checked", |tx| {
            tx.put(&r)?;
            tx.emit(&r.place, &r.subject(), &e)
        })?;
        shown(tx, r)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    pub rule: String,
    /// What you do not understand about it, or why you think that it is wrong.
    pub text: String,
}
operation!(Ask: AskIn => RuleOut, "rules.question", "Question a rule", "Asks whoever can change a rule about it. The rule stays in force meanwhile.");
impl Command for Ask {
    fn run(tx: &mut Tx, i: AskIn) -> Result<RuleOut, Fault> {
        let r = standing(tx, &i.rule)?;
        if tx.actor().member.is_empty() {
            return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this."));
        }
        let q = Question {
            id: tx.new_id(),
            rule: r.id.clone(),
            place: r.place.clone(),
            text: words(&i.text)?,
            by: tx.actor().author(),
            at: tx.now(),
            answer: None,
        };
        let e = RuleQuestioned { rule: r.id.clone(), question: q.id.clone(), answered: false };
        tx.as_system("whoever can read a rule can ask about it", |tx| {
            tx.put(&q)?;
            tx.emit(&r.place, &r.subject(), &e)
        })?;
        shown(tx, r)
    }
}
fn words(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > 4000 {
        return Err(Fault::invalid("Write up to 4,000 characters."));
    }
    Ok(text.to_owned())
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerIn {
    pub rule: String,
    pub question: String,
    pub text: String,
}
operation!(Answer: AnswerIn => RuleOut, "rules.answer", "Answer a question about a rule", "Answers someone who asked about a rule. To change the rule, do that where it is set.");
impl Command for Answer {
    fn run(tx: &mut Tx, i: AnswerIn) -> Result<RuleOut, Fault> {
        let r = standing(tx, &i.rule)?;
        if !may_change(tx, Some(&r.id), &r.place)? {
            tx.require(&r.place, Level::Manage)?;
        }
        let q = tx.get::<Question>(&(r.id.clone(), i.question))?;
        let mut q = q.ok_or_else(|| Fault::not_found("such question"))?;
        q.answer = Some(Closed { by: tx.actor().author(), at: tx.now(), reason: words(&i.text)? });
        let e = RuleQuestioned { rule: r.id.clone(), question: q.id.clone(), answered: true };
        tx.as_system("whoever can change a rule can answer for it", |tx| {
            tx.put(&q)?;
            tx.emit(&r.place, &r.subject(), &e)
        })?;
        shown(tx, r)
    }
}
