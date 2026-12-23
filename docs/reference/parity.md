<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# What agents can do

Everything on screen has a counterpart for agents, with the same rules and the same result. This page lists each one, and is made from the product itself.

161 views and actions. 64 are on screen, and each has an MCP tool, a command, and an API request. The screen can use nothing else, so there are no gaps. The checks refuse a change that would make one.

## access

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add member | Not on screen | `access_add_member` | `plumbline access add-member` |
| Add to team | Not on screen | `access_add_to_team` | `plumbline access add-to-team` |
| Create access token | Not on screen | `access_add_token` | `plumbline access add-token` |
| Audit log | Not on screen | `access_audit` | `plumbline access audit` |
| Change organization | Not on screen | `access_change_organization` | `plumbline access change-organization` |
| Change team | Not on screen | `access_change_team` | `plumbline access change-team` |
| New team | tickets | `access_create_team` | `plumbline access create-team` |
| Why can they do this? | Not on screen | `access_explain` | `plumbline access explain` |
| Give access | Not on screen | `access_give` | `plumbline access give` |
| Invitations | Not on screen | `access_invitations` | `plumbline access invitations` |
| Invite | Not on screen | `access_invite` | `plumbline access invite` |
| Who am I | everywhere, tickets | `access_me` | `plumbline access me` |
| Member | Not on screen | `access_member` | `plumbline access member` |
| Members | access, everywhere | `access_members` | `plumbline access members` |
| Organization | Not on screen | `access_organization` | `plumbline access organization` |
| Picture | Not on screen | `access_picture` | `plumbline access picture` |
| Who has access | Not on screen | `access_place` | `plumbline access place` |
| Remove from team | Not on screen | `access_remove_from_team` | `plumbline access remove-from-team` |
| Remove from organization | Not on screen | `access_remove_member` | `plumbline access remove-member` |
| Revoke access token | Not on screen | `access_revoke_token` | `plumbline access revoke-token` |
| Edit profile | Not on screen | `access_set_profile` | `plumbline access set-profile` |
| Change role | Not on screen | `access_set_role` | `plumbline access set-role` |
| Become sponsor | Not on screen | `access_set_sponsor` | `plumbline access set-sponsor` |
| Team | Not on screen | `access_team` | `plumbline access team` |
| Teams | outgoing, tickets | `access_teams` | `plumbline access teams` |
| Access tokens | Not on screen | `access_tokens` | `plumbline access tokens` |
| Who did this | Not on screen | `access_who` | `plumbline access who` |
| Withdraw invitation | Not on screen | `access_withdraw_invitation` | `plumbline access withdraw-invitation` |

## activity

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Activity | activity | `activity_list` | `plumbline activity list` |

## agents

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Lift emergency stop | Not on screen | `agents_lift_stop` | `plumbline agents lift-stop` |
| Stop all agents | Not on screen | `agents_stop_all` | `plumbline agents stop-all` |

## budgets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Budget | Not on screen | `budgets_get` | `plumbline budgets get` |
| Set budget | Not on screen | `budgets_set` | `plumbline budgets set` |

## checks

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Checks | Not on screen | `checks_list` | `plumbline checks list` |

## code

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Branches | Not on screen | `code_branches` | `plumbline code branches` |
| New repository | Not on screen | `code_create` | `plumbline code create` |
| Move branches | Not on screen | `code_push` | `plumbline code push` |
| Remove branch rule | Not on screen | `code_remove_rule` | `plumbline code remove-rule` |
| Repositories | Not on screen | `code_repositories` | `plumbline code repositories` |
| Repository | Not on screen | `code_repository` | `plumbline code repository` |
| Rule history | Not on screen | `code_rule_history` | `plumbline code rule-history` |
| Branch rules | Not on screen | `code_rules` | `plumbline code rules` |
| Set branch rule | Not on screen | `code_set_rule` | `plumbline code set-rule` |
| Tags | Not on screen | `code_tags` | `plumbline code tags` |

## docs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Documentation | help | `docs_list` | `plumbline docs list` |
| Read documentation | help | `docs_read` | `plumbline docs read` |
| Search documentation | help | `docs_search` | `plumbline docs search` |

## files

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Discard upload | Not on screen | `files_discard` | `plumbline files discard` |
| File | Not on screen | `files_get` | `plumbline files get` |
| Upload file | Not on screen | `files_put` | `plumbline files put` |

## machines

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Attach machine | Not on screen | `machines_add` | `plumbline machines add` |
| Find cache | Not on screen | `machines_cache` | `plumbline machines cache` |
| Finish step | Not on screen | `machines_finish` | `plumbline machines finish` |
| Machines | Not on screen | `machines_list` | `plumbline machines list` |
| Detach machine | Not on screen | `machines_remove` | `plumbline machines remove` |
| Still working | Not on screen | `machines_renew` | `plumbline machines renew` |
| Write to the log | Not on screen | `machines_say` | `plumbline machines say` |
| Secrets for a step | Not on screen | `machines_secrets` | `plumbline machines secrets` |
| Take work | Not on screen | `machines_take` | `plumbline machines take` |
| Is there work | Not on screen | `machines_waiting` | `plumbline machines waiting` |

## memory

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept fact | tickets | `memory_accept` | `plumbline memory accept` |
| Still holds | tickets | `memory_confirm` | `plumbline memory confirm` |
| Correct fact | tickets | `memory_correct` | `plumbline memory correct` |
| Restore fact | tickets | `memory_restore` | `plumbline memory restore` |
| Retire fact | tickets | `memory_retire` | `plumbline memory retire` |
| Remember | tickets | `memory_save` | `plumbline memory save` |
| Memory | tickets | `memory_search` | `plumbline memory search` |

## outgoing

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Outgoing address | outgoing | `outgoing_address` | `plumbline outgoing address` |
| New outgoing address | outgoing | `outgoing_create` | `plumbline outgoing create` |
| Deliveries | outgoing | `outgoing_deliveries` | `plumbline outgoing deliveries` |
| Delivery | outgoing | `outgoing_delivery` | `plumbline outgoing delivery` |
| Edit outgoing address | outgoing | `outgoing_edit` | `plumbline outgoing edit` |
| Outgoing web requests | outgoing | `outgoing_list` | `plumbline outgoing list` |
| Remove outgoing address | outgoing | `outgoing_remove` | `plumbline outgoing remove` |
| Send again | outgoing | `outgoing_repeat` | `plumbline outgoing repeat` |
| Send all that failed again | outgoing | `outgoing_repeat_failed` | `plumbline outgoing repeat-failed` |
| Send a test | outgoing | `outgoing_try` | `plumbline outgoing try` |

## proposals

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Break down a goal | tickets | `proposals_ask` | `plumbline proposals ask` |
| New tickets from proposal | tickets | `proposals_create` | `plumbline proposals create` |
| Drop proposal | tickets | `proposals_drop` | `plumbline proposals drop` |
| Proposal | tickets | `proposals_get` | `plumbline proposals get` |
| Proposals | tickets | `proposals_list` | `plumbline proposals list` |
| Write proposal | tickets | `proposals_write` | `plumbline proposals write` |

## runs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cancel run | Not on screen | `runs_cancel` | `plumbline runs cancel` |
| Why it failed | Not on screen | `runs_explain` | `plumbline runs explain` |
| Files of a run | Not on screen | `runs_files` | `plumbline runs files` |
| Run | Not on screen | `runs_get` | `plumbline runs get` |
| Runs | Not on screen | `runs_list` | `plumbline runs list` |
| Log | Not on screen | `runs_log` | `plumbline runs log` |
| Pause run | Not on screen | `runs_pause` | `plumbline runs pause` |
| Say what happened | Not on screen | `runs_record_step` | `plumbline runs record-step` |
| Run again | Not on screen | `runs_rerun` | `plumbline runs rerun` |
| Resume run | Not on screen | `runs_resume` | `plumbline runs resume` |

## secrets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Secrets | Not on screen | `secrets_list` | `plumbline secrets list` |
| Remove secret | Not on screen | `secrets_remove` | `plumbline secrets remove` |
| Save secret | Not on screen | `secrets_set` | `plumbline secrets set` |

## teams

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Change team workflow | Not on screen | `teams_set_workflow` | `plumbline teams set-workflow` |
| Team workflow | tickets | `teams_workflow` | `plumbline teams workflow` |

## templates

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Template | tickets | `templates_get` | `plumbline templates get` |
| Templates | tickets | `templates_list` | `plumbline templates list` |
| Remove template | tickets | `templates_remove` | `plumbline templates remove` |
| Save template | tickets | `templates_save` | `plumbline templates save` |
| Save as template | tickets | `templates_save_ticket` | `plumbline templates save-ticket` |
| Create from template | tickets | `templates_use` | `plumbline templates use` |

## tests

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Assign test | Not on screen | `tests_assign` | `plumbline tests assign` |
| History of a test | Not on screen | `tests_history` | `plumbline tests history` |
| Test results | Not on screen | `tests_results` | `plumbline tests results` |
| Set test aside | Not on screen | `tests_set_aside` | `plumbline tests set-aside` |
| Count test again | Not on screen | `tests_take_back` | `plumbline tests take-back` |
| Unreliable tests | Not on screen | `tests_unreliable` | `plumbline tests unreliable` |

## tickets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept text | tickets | `tickets_accept` | `plumbline tickets accept` |
| Change many tickets | Not on screen | `tickets_apply` | `plumbline tickets apply` |
| Cancel ticket | tickets | `tickets_cancel` | `plumbline tickets cancel` |
| Claim | tickets | `tickets_claim` | `plumbline tickets claim` |
| Claim next | Not on screen | `tickets_claim_next` | `plumbline tickets claim-next` |
| Conflicts | tickets | `tickets_conflicts` | `plumbline tickets conflicts` |
| Starting context | tickets | `tickets_context` | `plumbline tickets context` |
| New ticket | tickets | `tickets_create` | `plumbline tickets create` |
| Finish | tickets | `tickets_finish` | `plumbline tickets finish` |
| Ticket | tickets | `tickets_get` | `plumbline tickets get` |
| Repository guidance | Not on screen | `tickets_guidance` | `plumbline tickets guidance` |
| Hand back for review | tickets | `tickets_hand_back` | `plumbline tickets hand-back` |
| Ticket history | tickets | `tickets_history` | `plumbline tickets history` |
| Link tickets | tickets | `tickets_link` | `plumbline tickets link` |
| Tickets | tickets | `tickets_list` | `plumbline tickets list` |
| Move to another team | Not on screen | `tickets_move` | `plumbline tickets move` |
| Write note | tickets | `tickets_note` | `plumbline tickets note` |
| Notes | Not on screen | `tickets_notes` | `plumbline tickets notes` |
| Get tickets for offline use | Not on screen | `tickets_pull` | `plumbline tickets pull` |
| Put off | tickets | `tickets_put_off` | `plumbline tickets put-off` |
| Ready work | tickets | `tickets_ready` | `plumbline tickets ready` |
| Release | tickets | `tickets_release` | `plumbline tickets release` |
| Renew hold | Not on screen | `tickets_renew` | `plumbline tickets renew` |
| Reopen | tickets | `tickets_reopen` | `plumbline tickets reopen` |
| Change status | tickets | `tickets_set_status` | `plumbline tickets set-status` |
| Settle conflict | tickets | `tickets_settle_conflict` | `plumbline tickets settle-conflict` |
| Summarize ticket | tickets | `tickets_summarize` | `plumbline tickets summarize` |
| Send offline edits | Not on screen | `tickets_sync` | `plumbline tickets sync` |
| Take over | tickets | `tickets_take_over` | `plumbline tickets take-over` |
| Remove link | Not on screen | `tickets_unlink` | `plumbline tickets unlink` |
| Edit ticket | tickets | `tickets_update` | `plumbline tickets update` |
| Why not ready | tickets | `tickets_why` | `plumbline tickets why` |

## work

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cancel lengthy work | activity | `work_cancel` | `plumbline work cancel` |
| Lengthy work | activity | `work_get` | `plumbline work get` |
| All lengthy work | activity | `work_list` | `plumbline work list` |

## workflows

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept workflow | Not on screen | `workflows_accept` | `plumbline workflows accept` |
| Check a workflow | Not on screen | `workflows_check` | `plumbline workflows check` |
| Workflow | Not on screen | `workflows_get` | `plumbline workflows get` |
| What it considered | Not on screen | `workflows_history` | `plumbline workflows history` |
| Workflows in code | Not on screen | `workflows_in_code` | `plumbline workflows in-code` |
| Workflows | Not on screen | `workflows_list` | `plumbline workflows list` |
| Pause workflow | Not on screen | `workflows_pause` | `plumbline workflows pause` |
| Receive a web request | Not on screen | `workflows_receive` | `plumbline workflows receive` |
| Remove workflow | Not on screen | `workflows_remove` | `plumbline workflows remove` |
| Replay event | Not on screen | `workflows_replay` | `plumbline workflows replay` |
| Save workflow | Not on screen | `workflows_save` | `plumbline workflows save` |
| Start | Not on screen | `workflows_start` | `plumbline workflows start` |
| Take over | Not on screen | `workflows_take_over` | `plumbline workflows take-over` |
| Turn on | Not on screen | `workflows_turn_on` | `plumbline workflows turn-on` |
| Versions | Not on screen | `workflows_versions` | `plumbline workflows versions` |
| Why it did or did not start | Not on screen | `workflows_why` | `plumbline workflows why` |

## Left to a person

An agent cannot do these. It is told what is needed and given a link for the person.

- Enter or set up a person's own sign-in: a password, passkey, or second factor.
- See the value of a new access token. Whoever creates a token makes its secret, and Plumbline never has it.
- Confirm what a policy reserves for a person.

## Addresses that are not operations

| Address | What it is | What an agent uses |
|---|---|---|
| `/mcp/{org}` | Model Context Protocol. | This is how agents reach every operation. |
| `/api/v1/{org}/follow` | What happens, as it happens, for keeping a page current. | Follow a resource with subscriptions/listen. |
| `/api/catalog` | Every operation and event. | tools/list and resources/templates/list. |
| `/files/{org}` | Takes a file of any size. | files_put for up to 2 MB. For more, this same address with the agent's access token. |
| `/files/{org}/{file}` | Gives a file, or a part of it. | files_get for up to 2 MB. For more, this same address with the agent's access token. |
| `/hooks/{org}/{workflow}/{name}` | Another service starts a workflow with a web request it signs. | Start the workflow yourself with runs_start. This is for services that can only send web requests. |
| `/machines/{org}/files` | A machine keeps a file or cache of the step it is running. | Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run. |
| `/machines/{org}/files/{file}` | A machine gets a file or cache that its step uses. | Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run. |
| `/sign-in/{org}` | Signs a person in, in their browser. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/sign-out` | Forgets the browser's sign-in. | Nothing to do: an agent is not signed in between requests. |
| `/git/{org}/{repo}/info/refs` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
| `/git/{org}/{repo}/git-upload-pack` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
| `/git/{org}/{repo}/git-receive-pack` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
