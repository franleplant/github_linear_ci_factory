// Shared parts. Areas use these and do not make their own, so every view has the same states
// (QUAL-8) and moving between areas never feels like changing products (NAV-1).
// `docs/INTERFACE.md` shows how they go together.
export { Reaches } from "./reach";
export { Through } from "./through";
export { LevelSelect, PlaceAccess, SubjectName, TakenAway, keyOf, levelOptions, levels, subjectFrom, useSubjects, useTeams, visibilities } from "./access";
export { Act, type ActProps } from "./act";
export { ChangedLines, type ChangedRange, Code, CodeSnippet, Counts, Diagram, type LineRange, rangeHash, rangeIn } from "./code";
export { useBeside, useOpenBeside } from "./beside";
export { type Command, Keys, Repeated, useCommand } from "./commands";
export { Dialog } from "./dialog";
export { Follow, canFollow, followWord, useFollowChoices } from "./follow";
export { ThingsField, mention, namedLike } from "./find";
export { type Naming, type Offer, Offers, namingAt, usePeople, useThings } from "./naming";
export { fill } from "./kept";
export { CheckField, Form, Hint, FormButton, HereAgain, useKept, type Option, Part, Picker, SelectField, TextField } from "./form";

export { Given } from "./given";
export { More, Row, Rows, Tabs } from "./list";
export { type Choice, Menu } from "./menu";
export { Anchored, AskedFor, type Crumb, Facts, Nowhere, ObjectPage, Page, Rarely, Rest, Section, Side, copyLink } from "./page";
export { SeenEnd, useCameNear, useInView } from "./seen";
export { Save, SaveDialog, Unsave } from "./save";
export { Written } from "./written";
export { type Screen, screen } from "./screen";
export { Copyable, longSecret, useSecret, writtenSecret } from "./secret";
export { InBrief, Said, references } from "./said";
export { WhereFrom, askOrigin, nameIn, useExplained } from "./origin";
export { Loaded, Notice, RefusalText } from "./states";
export { type Mark, StatusMark, Tag, type Tone } from "./status";
export { usePlaces } from "./publishing";
export { Shows, holdsUp, shows, useBrief } from "./brief";
export { About, type Area, Commit, type Connection, EvidenceOf, type Found, type Glance, InShort, type Kind, Preview, Reference, References, WithNames, short, useAreas, useGlance, useKind, useKinds } from "./things";
export { Day, Lasting, Time, useNow } from "./time";
export { Share, type Span, Timeline } from "./timeline";
export { SteerButton, Steered, SteeringCard } from "./steer";
export { UNDO_SECONDS, toast } from "./toast";
export { OutcomeOf, PartlyMark, RunMark, outcomeIn, runStates, useRunFlags } from "./run";
export { EVERYONE, Avatar, By, Named, NamesLead, Who, WhoByName, useMembers, useNames } from "./who";
export { Peek, Tip } from "./tip";
export { Questions } from "./questions";
export { WishMark } from "./wish";
export { AskedChange, Reworded, RewordedTicket } from "./reworded";
export { yoursFirst } from "./teams";
export { type Prefs, prefs, setPrefs, usePrefs } from "./prefs";

// What conversations need besides.
export { Asked } from "./act";
export { MessageButton } from "./message";
export { Emoji, useEmoji } from "./said";
export { Waiting } from "./states";
