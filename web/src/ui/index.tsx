// Shared parts. Areas use these and do not make their own, so every view has the same states
// (QUAL-8) and moving between areas never feels like changing products (NAV-1).
// `docs/INTERFACE.md` shows how they go together.
export { Act, type ActProps, Asked } from "./act";
export { type Command, Keys, Repeated, useCommand } from "./commands";
export { Dialog } from "./dialog";
export { CheckField, Form, FormButton, type Option, Picker, SelectField, TextField } from "./form";
export { More, Row, Rows, Tabs } from "./list";
export { type Choice, Menu } from "./menu";
export { Anchored, type Crumb, Facts, ObjectPage, Page, Section, Side, copyLink } from "./page";
export { Emoji, Said, useEmoji } from "./said";
export { Loaded, Notice, Waiting, RefusalText } from "./states";
export { type Mark, StatusMark, Tag, type Tone } from "./status";
export { type Area, type Connection, type Found, type Glance, type Kind, Reference, useGlance } from "./things";
export { Time, useNow } from "./time";
export { UNDO_SECONDS, toast } from "./toast";
export { Avatar, Who, WhoByName, useMembers, useNames } from "./who";
