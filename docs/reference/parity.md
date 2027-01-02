<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# What agents can do

Everything on screen has a counterpart for agents, with the same rules and the same result. This page lists each one, and is made from the product itself.

873 views and actions. 813 are on screen, and each has an MCP tool, a command, and an API request. The screen can use nothing else, so there are no gaps. The checks refuse a change that would make one.

## access

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add member | access | `access_add_member` | `plumbline access add-member` |
| Add to team | access, everywhere | `access_add_to_team` | `plumbline access add-to-team` |
| Create access token | access | `access_add_token` | `plumbline access add-token` |
| Answer access review | access | `access_answer_review` | `plumbline access answer-review` |
| Audit log | access | `access_audit` | `plumbline access audit` |
| Before you hand over agents | access | `access_before_hand_over` | `plumbline access before-hand-over` |
| Change organization | access | `access_change_organization` | `plumbline access change-organization` |
| Change team | access | `access_change_team` | `plumbline access change-team` |
| New team | access, tickets | `access_create_team` | `plumbline access create-team` |
| Delete organization | access | `access_delete_organization` | `plumbline access delete-organization` |
| Why can they do this? | access | `access_explain` | `plumbline access explain` |
| Follow a group | access | `access_follow_group` | `plumbline access follow-group` |
| Give access | access, everywhere, tickets | `access_give` | `plumbline access give` |
| Groups of the identity provider | access | `access_groups` | `plumbline access groups` |
| Hand over agents | access | `access_hand_over` | `plumbline access hand-over` |
| What is held up | access | `access_held_up` | `plumbline access held-up` |
| Invitations | access, imports | `access_invitations` | `plumbline access invitations` |
| Invite | access | `access_invite` | `plumbline access invite` |
| Let access tokens work longer | access | `access_keep_tokens` | `plumbline access keep-tokens` |
| Let access tokens run out | Not on screen | `access_let_tokens_end` | `plumbline access let-tokens-end` |
| Who am I | access, agents, chat, code, everywhere, exports, home, plans, pulls, tickets, workflows | `access_me` | `plumbline access me` |
| Member | access, activity, agents | `access_member` | `plumbline access member` |
| Members | access, agents, chat, documents, everywhere | `access_members` | `plumbline access members` |
| Organization | access, everywhere, home, imports | `access_organization` | `plumbline access organization` |
| Picture | everywhere | `access_picture` | `plumbline access picture` |
| Pictures | everywhere | `access_pictures` | `plumbline access pictures` |
| Who has access | everywhere | `access_place` | `plumbline access place` |
| Put team inside another | access, everywhere | `access_place_team` | `plumbline access place-team` |
| Remove from team | access, everywhere | `access_remove_from_team` | `plumbline access remove-from-team` |
| Remove from organization | access | `access_remove_member` | `plumbline access remove-member` |
| Access review | access | `access_review` | `plumbline access review` |
| When access is reviewed | access | `access_review_rules` | `plumbline access review-rules` |
| Access reviews | access | `access_reviews` | `plumbline access reviews` |
| Revoke access token | access | `access_revoke_token` | `plumbline access revoke-token` |
| Edit profile | access | `access_set_profile` | `plumbline access set-profile` |
| Let the provider manage members | access | `access_set_provisioning` | `plumbline access set-provisioning` |
| Set when access is reviewed | access | `access_set_review_rules` | `plumbline access set-review-rules` |
| Change role | access | `access_set_role` | `plumbline access set-role` |
| Set up single sign-on | access | `access_set_single_sign_on` | `plumbline access set-single-sign-on` |
| Answer for agent | access, agents | `access_set_sponsor` | `plumbline access set-sponsor` |
| Single sign-on | access | `access_single_sign_on` | `plumbline access single-sign-on` |
| Review access now | access | `access_start_review` | `plumbline access start-review` |
| Team | access, home | `access_team` | `plumbline access team` |
| Teams | access, agents, chat, code, everywhere, evidence, home, outgoing, plans, programs, pulls, start, tickets, workflows | `access_teams` | `plumbline access teams` |
| Access tokens | access | `access_tokens` | `plumbline access tokens` |
| Who did this | access, everywhere, tickets | `access_who` | `plumbline access who` |
| Withdraw invitation | access | `access_withdraw_invitation` | `plumbline access withdraw-invitation` |

## account

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Stop recovery | account | `account_cancel_recovery` | `plumbline account cancel-recovery` |
| New organization | account | `account_create_organization` | `plumbline account create-organization` |
| Delete your account | account | `account_delete` | `plumbline account delete` |
| Signed-in devices | account | `account_devices` | `plumbline account devices` |
| Edit your name | account | `account_edit` | `plumbline account edit` |
| Join organization | account | `account_join` | `plumbline account join` |
| Your account | account, code, everywhere | `account_me` | `plumbline account me` |
| Your organizations | account, code, everywhere | `account_organizations` | `plumbline account organizations` |
| Remove email address | account | `account_remove_email` | `plumbline account remove-email` |
| Remove passkey | account | `account_remove_passkey` | `plumbline account remove-passkey` |
| Remove password | account | `account_remove_password` | `plumbline account remove-password` |
| Restore organization | account | `account_restore_organization` | `plumbline account restore-organization` |
| Get a new recovery code | account | `account_set_recovery_code` | `plumbline account set-recovery-code` |
| Sign out | account | `account_sign_out` | `plumbline account sign-out` |

## activity

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Activity | activity, agents | `activity_list` | `plumbline activity list` |

## agent_programs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Agent programs | agents | `agent_programs_list` | `plumbline agent-programs list` |
| Remove an agent program | agents | `agent_programs_remove` | `plumbline agent-programs remove` |
| Choose an agent program | agents | `agent_programs_set` | `plumbline agent-programs set` |

## agents

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept what an agent remembers | agents | `agents_accept_memory` | `plumbline agents accept-memory` |
| What agents asked for | agents | `agents_access_asked` | `plumbline agents access-asked` |
| Add ready-made workflow | agents | `agents_add_ready_made` | `plumbline agents add-ready-made` |
| Add another like it | agents | `agents_another` | `plumbline agents another` |
| Apply improvement | agents | `agents_apply_improvement` | `plumbline agents apply-improvement` |
| Ask for access | Not on screen | `agents_ask_access` | `plumbline agents ask-access` |
| Assign a task to an agent | agents | `agents_assign` | `plumbline agents assign` |
| Tasks at their limit | agents | `agents_at_limit` | `plumbline agents at-limit` |
| Check an agent | agents | `agents_check` | `plumbline agents check` |
| Agents that get nowhere | agents | `agents_circling` | `plumbline agents circling` |
| Compare versions of an agent | agents | `agents_compare` | `plumbline agents compare` |
| Compare versions of a workflow | agents | `agents_compare_workflow` | `plumbline agents compare-workflow` |
| Comparison of two versions | agents | `agents_comparison` | `plumbline agents comparison` |
| Comparisons of an agent | agents | `agents_comparisons` | `plumbline agents comparisons` |
| Correct what an agent remembers | agents | `agents_correct_memory` | `plumbline agents correct-memory` |
| Write from a description | agents | `agents_draft` | `plumbline agents draft` |
| End these tasks | agents | `agents_end_tasks` | `plumbline agents end-tasks` |
| Flow of work | agents | `agents_flow` | `plumbline agents flow` |
| Make an agent forget | agents | `agents_forget` | `plumbline agents forget` |
| Agent | agents | `agents_get` | `plumbline agents get` |
| Read a draft | agents | `agents_get_draft` | `plumbline agents get-draft` |
| Give the access | agents | `agents_give_access` | `plumbline agents give-access` |
| Give more | agents, home | `agents_give_more` | `plumbline agents give-more` |
| Hand its machine back | agents | `agents_hand_back` | `plumbline agents hand-back` |
| Propose an improvement | agents | `agents_improve` | `plumbline agents improve` |
| Propose an improvement to a workflow | agents | `agents_improve_workflow` | `plumbline agents improve-workflow` |
| Judge a task | agents | `agents_judge` | `plumbline agents judge` |
| Lift emergency stop | agents | `agents_lift_stop` | `plumbline agents lift-stop` |
| Agents | agents, plans, tickets, workflows | `agents_list` | `plumbline agents list` |
| What an agent remembers | agents | `agents_memory` | `plumbline agents memory` |
| Pause agent | agents | `agents_pause` | `plumbline agents pause` |
| Quality of work | agents | `agents_quality` | `plumbline agents quality` |
| Ready-made workflows | agents | `agents_ready_made` | `plumbline agents ready-made` |
| Refuse the access | agents, home | `agents_refuse_access` | `plumbline agents refuse-access` |
| Let agent go on | agents | `agents_resume` | `plumbline agents resume` |
| Save agent | agents | `agents_save` | `plumbline agents save` |
| Change an agent's limit | agents | `agents_set_limit` | `plumbline agents set-limit` |
| Stop all agents | agents | `agents_stop_all` | `plumbline agents stop-all` |
| Take over its machine | agents | `agents_take_machine` | `plumbline agents take-machine` |
| Take over agent | agents | `agents_take_over` | `plumbline agents take-over` |
| Tell a working agent | agents | `agents_tell` | `plumbline agents tell` |
| Tell several working agents | agents | `agents_tell_these` | `plumbline agents tell-these` |
| Record of an agent | agents | `agents_transcript` | `plumbline agents transcript` |
| Versions of an agent | agents | `agents_versions` | `plumbline agents versions` |
| Agent at work | agents | `agents_work` | `plumbline agents work` |
| Comparisons of a workflow | agents | `agents_workflow_comparisons` | `plumbline agents workflow-comparisons` |

## approvals

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| What new agents ask first | agents | `approvals_for_new` | `plumbline approvals for-new` |
| One approval | agents | `approvals_get` | `plumbline approvals get` |
| Approvals | agents | `approvals_list` | `plumbline approvals list` |
| What an agent asks first | agents | `approvals_of_agent` | `plumbline approvals of-agent` |
| What all agents ask first | agents | `approvals_of_agents` | `plumbline approvals of-agents` |
| Actions that need approval | agents | `approvals_policies` | `plumbline approvals policies` |
| Set what an agent asks first | agents | `approvals_set_for_agent` | `plumbline approvals set-for-agent` |
| Set which agents ask first | agents | `approvals_set_for_agents` | `plumbline approvals set-for-agents` |
| Set what new agents ask first | agents | `approvals_set_for_new` | `plumbline approvals set-for-new` |
| Set which actions need approval | agents | `approvals_set_policy` | `plumbline approvals set-policy` |

## assistant

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Let it pass on, or not | agents | `assistant_answer` | `plumbline assistant answer` |
| Get an agent of your own | agents | `assistant_begin` | `plumbline assistant begin` |
| Let your own agent go | agents | `assistant_end` | `plumbline assistant end` |
| End a standing request | agents | `assistant_end_standing` | `plumbline assistant end-standing` |
| Hand on work | Not on screen | `assistant_hand` | `plumbline assistant hand` |
| Rule for agents of one's own | agents | `assistant_policy` | `plumbline assistant policy` |
| Set the rule for agents of one's own | agents | `assistant_set_policy` | `plumbline assistant set-policy` |
| Set a standing request | agents | `assistant_set_standing` | `plumbline assistant set-standing` |
| Your own agent | agents | `assistant_show` | `plumbline assistant show` |

## budgets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Budget | agents, workflows | `budgets_get` | `plumbline budgets get` |
| Let work go on | home, workflows | `budgets_let_go_on` | `plumbline budgets let-go-on` |
| Budgets | workflows | `budgets_list` | `plumbline budgets list` |
| Set budget | agents, workflows | `budgets_set` | `plumbline budgets set` |
| What waits for money | workflows | `budgets_waiting` | `plumbline budgets waiting` |

## chat

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add emoji | chat | `chat_add_emoji` | `plumbline chat add-emoji` |
| Add to channel | chat | `chat_add_members` | `plumbline chat add-members` |
| Archive channel | chat | `chat_archive_channel` | `plumbline chat archive-channel` |
| Arrange channels | chat | `chat_arrange_channels` | `plumbline chat arrange-channels` |
| Catch up | chat | `chat_catch_up` | `plumbline chat catch-up` |
| Changes in a conversation | chat | `chat_changes` | `plumbline chat changes` |
| Channel details | chat | `chat_channel` | `plumbline chat channel` |
| Channels | agents, chat, holds, workflows | `chat_channels` | `plumbline chat channels` |
| Connect a shared channel | chat | `chat_connect_channel` | `plumbline chat connect-channel` |
| New channel | chat | `chat_create_channel` | `plumbline chat create-channel` |
| Delete message | chat | `chat_delete` | `plumbline chat delete` |
| Delete group | chat | `chat_delete_group` | `plumbline chat delete-group` |
| Delete section | chat | `chat_delete_section` | `plumbline chat delete-section` |
| Leave a shared channel | chat | `chat_disconnect_channel` | `plumbline chat disconnect-channel` |
| Drafts | chat | `chat_drafts` | `plumbline chat drafts` |
| Edit message | chat | `chat_edit` | `plumbline chat edit` |
| Edit channel | chat | `chat_edit_channel` | `plumbline chat edit-channel` |
| Emoji | chat, everywhere | `chat_emoji` | `plumbline chat emoji` |
| Follow | chat | `chat_follow` | `plumbline chat follow` |
| Message | chat | `chat_get` | `plumbline chat get` |
| Groups | chat | `chat_groups` | `plumbline chat groups` |
| Agents that hear you | agents, chat | `chat_hears` | `plumbline chat hears` |
| Join channel | chat | `chat_join_channel` | `plumbline chat join-channel` |
| Stay in channels | chat | `chat_keep_channels` | `plumbline chat keep-channels` |
| Leave channel | chat | `chat_leave_channel` | `plumbline chat leave-channel` |
| Leave channels | chat | `chat_leave_channels` | `plumbline chat leave-channels` |
| Mentioned in | chat | `chat_linked` | `plumbline chat linked` |
| Make a document | chat | `chat_make_document` | `plumbline chat make-document` |
| Make a ticket | chat | `chat_make_ticket` | `plumbline chat make-ticket` |
| Mark as read | chat, home | `chat_mark_read` | `plumbline chat mark-read` |
| Mark as unread | chat | `chat_mark_unread` | `plumbline chat mark-unread` |
| Mentions | chat | `chat_mentions` | `plumbline chat mentions` |
| Mute channel | chat | `chat_mute_channel` | `plumbline chat mute-channel` |
| Mute channels | chat | `chat_mute_channels` | `plumbline chat mute-channels` |
| New direct message | chat, everywhere | `chat_open_direct` | `plumbline chat open-direct` |
| Chat | chat | `chat_overview` | `plumbline chat overview` |
| Pin | chat | `chat_pin` | `plumbline chat pin` |
| Pinned | chat | `chat_pinned` | `plumbline chat pinned` |
| Send | agents, chat, home, pulls, tickets | `chat_post` | `plumbline chat post` |
| Previews | chat | `chat_previews` | `plumbline chat previews` |
| React | chat | `chat_react` | `plumbline chat react` |
| Conversation | chat, pulls | `chat_read` | `plumbline chat read` |
| Remove emoji | chat | `chat_remove_emoji` | `plumbline chat remove-emoji` |
| Remove from channel | chat | `chat_remove_member` | `plumbline chat remove-member` |
| How long messages are kept | chat | `chat_retention` | `plumbline chat retention` |
| Save draft | chat | `chat_save_draft` | `plumbline chat save-draft` |
| Save group | chat | `chat_save_group` | `plumbline chat save-group` |
| Save section | chat | `chat_save_section` | `plumbline chat save-section` |
| Send later | chat | `chat_schedule` | `plumbline chat schedule` |
| Scheduled | chat | `chat_scheduled` | `plumbline chat scheduled` |
| Search messages | chat | `chat_search` | `plumbline chat search` |
| Set quiet times | chat | `chat_set_quiet` | `plumbline chat set-quiet` |
| Set how long messages are kept | chat | `chat_set_retention` | `plumbline chat set-retention` |
| Choose who is in a shared channel | chat | `chat_set_shared_members` | `plumbline chat set-shared-members` |
| Set status | chat | `chat_set_status` | `plumbline chat set-status` |
| Share with another organization | chat | `chat_share_channel` | `plumbline chat share-channel` |
| Channels of other organizations | chat | `chat_shared` | `plumbline chat shared` |
| Follow in channel | chat | `chat_show_discussion` | `plumbline chat show-discussion` |
| Your status | chat | `chat_status` | `plumbline chat status` |
| Stop sharing | chat | `chat_stop_sharing` | `plumbline chat stop-sharing` |
| Unread | chat | `chat_unread` | `plumbline chat unread` |
| Do not send | chat | `chat_unschedule` | `plumbline chat unschedule` |

## checks

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Who gives a check | code | `checks_given` | `plumbline checks given` |
| Checks | pulls, workflows | `checks_list` | `plumbline checks list` |
| Checks of several versions | code, pulls | `checks_of_versions` | `plumbline checks of-versions` |
| Checks to ask for | code | `checks_offered` | `plumbline checks offered` |
| Report a check | Not on screen | `checks_report` | `plumbline checks report` |

## code

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Who owns a file | code | `code_about_path` | `plumbline code about-path` |
| Accept change to rules | Not on screen | `code_accept` | `plumbline code accept` |
| Add key | code | `code_add_key` | `plumbline code add-key` |
| Allow credential | code | `code_allow_secret` | `plumbline code allow-secret` |
| Archive repository | code | `code_archive` | `plumbline code archive` |
| Repositories on their way | code | `code_arrivals` | `plumbline code arrivals` |
| Who wrote each line | code | `code_blame` | `plumbline code blame` |
| Branches | code, evidence, pulls | `code_branches` | `plumbline code branches` |
| Cancel transfer | code | `code_cancel_transfer` | `plumbline code cancel-transfer` |
| Commit | code | `code_commit` | `plumbline code commit` |
| Lines changed by a commit | code | `code_commit_diff` | `plumbline code commit-diff` |
| Commits | code | `code_commits` | `plumbline code commits` |
| Compare | code, pulls | `code_compare` | `plumbline code compare` |
| Compare with original | code | `code_compare_fork` | `plumbline code compare-fork` |
| New repository | code | `code_create` | `plumbline code create` |
| New release | code | `code_create_release` | `plumbline code create-release` |
| Critical code | code | `code_critical` | `plumbline code critical` |
| Delete repository | code | `code_delete` | `plumbline code delete` |
| Delete release | code | `code_delete_release` | `plumbline code delete-release` |
| Deleted repositories | code | `code_deleted` | `plumbline code deleted` |
| Dependencies | code | `code_dependencies` | `plumbline code dependencies` |
| Describe a part | code | `code_describe_part` | `plumbline code describe-part` |
| Changed lines | code | `code_diff` | `plumbline code diff` |
| Dismiss vulnerability | code | `code_dismiss_vulnerability` | `plumbline code dismiss-vulnerability` |
| Draft release notes | code | `code_draft_notes` | `plumbline code draft-notes` |
| Edit files | code, workflows | `code_edit` | `plumbline code edit` |
| Edit release | code | `code_edit_release` | `plumbline code edit-release` |
| Edit repository | code | `code_edit_repository` | `plumbline code edit-repository` |
| File | code | `code_file` | `plumbline code file` |
| Locked files | Not on screen | `code_file_locks` | `plumbline code file-locks` |
| All files | code | `code_files` | `plumbline code files` |
| Find a branch or tag | code, pulls | `code_find_version` | `plumbline code find-version` |
| Folder | code | `code_folder` | `plumbline code folder` |
| Fork repository | code | `code_fork` | `plumbline code fork` |
| Forks | code | `code_forks` | `plumbline code forks` |
| One release | code | `code_get_release` | `plumbline code get-release` |
| What a change of visibility means | code | `code_if_visibility` | `plumbline code if-visibility` |
| Keys | code | `code_keys` | `plumbline code keys` |
| Lock file | Not on screen | `code_lock_file` | `plumbline code lock-file` |
| Look up name | code | `code_look_up` | `plumbline code look-up` |
| Map | code | `code_map` | `plumbline code map` |
| Mirror now | code | `code_mirror_now` | `plumbline code mirror-now` |
| Mirrors | code | `code_mirrors` | `plumbline code mirrors` |
| Note that you read a file | code | `code_note_read` | `plumbline code note-read` |
| Transfer repository | code | `code_offer_transfer` | `plumbline code offer-transfer` |
| Offered transfer | code | `code_offered_transfer` | `plumbline code offered-transfer` |
| Code owners | code | `code_owners` | `plumbline code owners` |
| Part of the map | code | `code_part` | `plumbline code part` |
| Move branches | code | `code_push` | `plumbline code push` |
| Which version has it | everywhere | `code_released_in` | `plumbline code released-in` |
| Releases | code | `code_releases` | `plumbline code releases` |
| Remove key | code | `code_remove_key` | `plumbline code remove-key` |
| Remove branch rule | code | `code_remove_rule` | `plumbline code remove-rule` |
| Repositories | agents, code, everywhere, plans, pulls, workflows | `code_repositories` | `plumbline code repositories` |
| Repository | code, everywhere, evidence, pulls, workflows | `code_repository` | `plumbline code repository` |
| Restore repository | code | `code_restore` | `plumbline code restore` |
| Rule history | Not on screen | `code_rule_history` | `plumbline code rule-history` |
| Branch rules | code, settings, workflows | `code_rules` | `plumbline code rules` |
| Search code | code | `code_search` | `plumbline code search` |
| Credentials in code | code | `code_secrets` | `plumbline code secrets` |
| Set mirror | code | `code_set_mirror` | `plumbline code set-mirror` |
| Set branch rule | code | `code_set_rule` | `plumbline code set-rule` |
| Change visibility | code | `code_set_visibility` | `plumbline code set-visibility` |
| Git over SSH | code | `code_ssh` | `plumbline code ssh` |
| Stop mirror | code | `code_stop_mirror` | `plumbline code stop-mirror` |
| Sync fork | code | `code_sync_fork` | `plumbline code sync-fork` |
| Tags | code | `code_tags` | `plumbline code tags` |
| Take over repository | code | `code_take_over` | `plumbline code take-over` |
| What a template gives | code | `code_template` | `plumbline code template` |
| Open archived repository | code | `code_unarchive` | `plumbline code unarchive` |
| Take back dismissal | code | `code_undismiss_vulnerability` | `plumbline code undismiss-vulnerability` |
| Unlock file | Not on screen | `code_unlock_file` | `plumbline code unlock-file` |
| Known vulnerabilities | code | `code_vulnerabilities` | `plumbline code vulnerabilities` |
| Have a model describe parts | code | `code_write_descriptions` | `plumbline code write-descriptions` |

## components

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Component | workflows | `components_get` | `plumbline components get` |
| Components | workflows | `components_list` | `plumbline components list` |

## conformance

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Check against the models | access | `conformance_get` | `plumbline conformance get` |

## connections

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Choose tools | agents | `connections_allow` | `plumbline connections allow` |
| Connect a service | agents, home | `connections_connect` | `plumbline connections connect` |
| Disconnect a service | agents | `connections_disconnect` | `plumbline connections disconnect` |
| Look for tools again | agents | `connections_find_tools` | `plumbline connections find-tools` |
| Connection | agents | `connections_get` | `plumbline connections get` |
| Go on without it | agents, home | `connections_go_without` | `plumbline connections go-without` |
| Connections | agents | `connections_list` | `plumbline connections list` |
| Receive from a service | Not on screen | `connections_receive` | `plumbline connections receive` |
| Services to connect | agents | `connections_services` | `plumbline connections services` |
| Try it now | agents | `connections_try_again` | `plumbline connections try-again` |

## corrections

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| What you asked for before | agents | `corrections_asked_before` | `plumbline corrections asked-before` |
| Change a correction | agents | `corrections_change` | `plumbline corrections change` |
| Finished before a correction | agents | `corrections_earlier` | `plumbline corrections earlier` |
| Correction | agents | `corrections_get` | `plumbline corrections get` |
| Say which corrections you read | Not on screen | `corrections_heard` | `plumbline corrections heard` |
| Keep a correction | agents | `corrections_keep` | `plumbline corrections keep` |
| Corrections | agents | `corrections_list` | `plumbline corrections list` |
| What people told your teams' agents | Not on screen | `corrections_mine` | `plumbline corrections mine` |
| Correct an agent for good | agents | `corrections_propose` | `plumbline corrections propose` |
| Have it done again | agents | `corrections_redo` | `plumbline corrections redo` |
| Retire a correction | agents | `corrections_retire` | `plumbline corrections retire` |
| What rests on the same guess | agents | `corrections_same_belief` | `plumbline corrections same-belief` |
| Say what is right, everywhere | agents | `corrections_set_right` | `plumbline corrections set-right` |

## customers

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Record a request | plans | `customers_ask` | `plumbline customers ask` |
| New ticket for a request | plans | `customers_create_ticket` | `plumbline customers create-ticket` |
| Customer | plans | `customers_get` | `plumbline customers get` |
| Let a workflow write to customers | plans | `customers_let_send` | `plumbline customers let-send` |
| Customers | plans | `customers_list` | `plumbline customers list` |
| Remove customer | plans | `customers_remove` | `plumbline customers remove` |
| Remove request | plans | `customers_remove_request` | `plumbline customers remove-request` |
| Save customer | plans | `customers_save` | `plumbline customers save` |
| Workflows that write to customers | plans | `customers_senders` | `plumbline customers senders` |
| Tell customer | plans | `customers_tell` | `plumbline customers tell` |
| Who wants it | plans | `customers_wanting` | `plumbline customers wanting` |

## cycles

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cycle | plans | `cycles_get` | `plumbline cycles get` |
| Cycles | plans, tickets | `cycles_list` | `plumbline cycles list` |

## dashboards

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Dashboard | plans | `dashboards_get` | `plumbline dashboards get` |
| Dashboards | plans | `dashboards_list` | `plumbline dashboards list` |
| Remove dashboard | plans | `dashboards_remove` | `plumbline dashboards remove` |
| Save dashboard | plans | `dashboards_save` | `plumbline dashboards save` |

## decisions

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Answer | agents, chat | `decisions_answer` | `plumbline decisions answer` |
| Answer together | Not on screen | `decisions_answer_together` | `plumbline decisions answer-together` |
| Answers to you | Not on screen | `decisions_answers` | `plumbline decisions answers` |
| Ask for a decision | chat | `decisions_ask` | `plumbline decisions ask` |
| Change the answer | chat | `decisions_change` | `plumbline decisions change` |
| End a standing answer | chat | `decisions_end_standing` | `plumbline decisions end-standing` |
| Decision | agents, chat | `decisions_get` | `plumbline decisions get` |
| Give back | chat | `decisions_give_back` | `plumbline decisions give-back` |
| Hand over | chat | `decisions_hand_over` | `plumbline decisions hand-over` |
| Say which answers you read | Not on screen | `decisions_heard` | `plumbline decisions heard` |
| Decisions | chat, tickets | `decisions_list` | `plumbline decisions list` |
| How much it asks | everywhere | `decisions_questions` | `plumbline decisions questions` |
| Set a standing answer | chat | `decisions_set_standing` | `plumbline decisions set-standing` |
| Let someone answer for you | chat | `decisions_stand_in` | `plumbline decisions stand-in` |
| Who answers for whom | chat | `decisions_stand_ins` | `plumbline decisions stand-ins` |
| Standing answers | chat | `decisions_standing` | `plumbline decisions standing` |
| Take | chat | `decisions_take` | `plumbline decisions take` |
| Withdraw | chat | `decisions_withdraw` | `plumbline decisions withdraw` |

## deployments

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Approve deployment | workflows | `deployments_approve` | `plumbline deployments approve` |
| Deployment | workflows | `deployments_get` | `plumbline deployments get` |
| Deployments | workflows | `deployments_list` | `plumbline deployments list` |
| Pause deployment | workflows | `deployments_pause` | `plumbline deployments pause` |
| Promote deployment | workflows | `deployments_promote` | `plumbline deployments promote` |
| Put deployment first | workflows | `deployments_put_first` | `plumbline deployments put-first` |
| Where it is live | everywhere | `deployments_reach` | `plumbline deployments reach` |
| Report health | Not on screen | `deployments_report` | `plumbline deployments report` |
| Resume deployment | workflows | `deployments_resume` | `plumbline deployments resume` |
| Roll back deployment | tickets, workflows | `deployments_roll_back` | `plumbline deployments roll-back` |
| Withdraw deployment | workflows | `deployments_withdraw` | `plumbline deployments withdraw` |

## directions

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Agree to a change of direction | plans | `directions_agree` | `plumbline directions agree` |
| Alter a change of direction | plans | `directions_alter` | `plumbline directions alter` |
| Drop a change of direction | plans | `directions_drop` | `plumbline directions drop` |
| Change of direction | plans | `directions_get` | `plumbline directions get` |
| Say which changes you read | Not on screen | `directions_heard` | `plumbline directions heard` |
| Changes of direction | plans | `directions_list` | `plumbline directions list` |
| What changed for your tickets | Not on screen | `directions_mine` | `plumbline directions mine` |
| Change direction | plans | `directions_propose` | `plumbline directions propose` |

## docs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Documentation | help | `docs_list` | `plumbline docs list` |
| Read documentation | help | `docs_read` | `plumbline docs read` |
| Search documentation | help | `docs_search` | `plumbline docs search` |

## documents

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Put document away | documents | `documents_archive` | `plumbline documents archive` |
| Say document is right | documents | `documents_check` | `plumbline documents check` |
| Comment on document | documents | `documents_comment` | `plumbline documents comment` |
| Compare versions | documents | `documents_compare` | `plumbline documents compare` |
| New document | documents, home | `documents_create` | `plumbline documents create` |
| Edit document | documents | `documents_edit` | `plumbline documents edit` |
| Document | documents | `documents_get` | `plumbline documents get` |
| History of document | documents | `documents_history` | `plumbline documents history` |
| Documents | documents, plans | `documents_list` | `plumbline documents list` |
| New ticket from passage | documents | `documents_make_ticket` | `plumbline documents make-ticket` |
| Mark document as read | documents | `documents_mark_read` | `plumbline documents mark-read` |
| Reply to comment | documents | `documents_reply` | `plumbline documents reply` |
| Settle comment | documents | `documents_resolve` | `plumbline documents resolve` |
| Go back to version | documents | `documents_restore` | `plumbline documents restore` |
| Edits since | documents | `documents_since` | `plumbline documents since` |
| Type in document | documents | `documents_type` | `plumbline documents type` |

## evidence

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Evidence behind something | evidence | `evidence_about` | `plumbline evidence about` |
| Confirm that it fits | evidence | `evidence_accept_match` | `plumbline evidence accept-match` |
| Accept report against claim | evidence | `evidence_accept_report` | `plumbline evidence accept-report` |
| Accept weakened check | evidence, pulls | `evidence_accept_warning` | `plumbline evidence accept-warning` |
| Add claim | evidence | `evidence_add_claim` | `plumbline evidence add-claim` |
| Ask for stronger evidence | evidence | `evidence_ask` | `plumbline evidence ask` |
| Evidence in short | everywhere, pulls | `evidence_brief` | `plumbline evidence brief` |
| Claim history | evidence | `evidence_claim_history` | `plumbline evidence claim-history` |
| Custom view of evidence | evidence | `evidence_custom_view` | `plumbline evidence custom-view` |
| Dispute claim | evidence | `evidence_dispute_claim` | `plumbline evidence dispute-claim` |
| Edit claim | evidence | `evidence_edit_claim` | `plumbline evidence edit-claim` |
| Tests that stop it | evidence | `evidence_failing_tests` | `plumbline evidence failing-tests` |
| Piece of evidence | evidence | `evidence_get` | `plumbline evidence get` |
| Link check to claim | evidence | `evidence_link` | `plumbline evidence link` |
| Evidence of a repository | evidence | `evidence_list` | `plumbline evidence list` |
| Say what is not shown | Not on screen | `evidence_not_shown` | `plumbline evidence not-shown` |
| Open ticket for failing case | evidence | `evidence_open_ticket` | `plumbline evidence open-ticket` |
| Evidence overview | evidence | `evidence_overview` | `plumbline evidence overview` |
| Add or remove critical code | evidence | `evidence_pick_code` | `plumbline evidence pick-code` |
| Pictures of a recording | Not on screen | `evidence_pictures` | `plumbline evidence pictures` |
| Evidence settings | evidence | `evidence_policy` | `plumbline evidence policy` |
| Property catalog | evidence | `evidence_properties` | `plumbline evidence properties` |
| Question this test | evidence | `evidence_question_test` | `plumbline evidence question-test` |
| Make evidence again | evidence | `evidence_repeat` | `plumbline evidence repeat` |
| Results of one report | evidence | `evidence_results` | `plumbline evidence results` |
| Review claim | evidence | `evidence_review_claim` | `plumbline evidence review-claim` |
| Change evidence settings | evidence | `evidence_set_policy` | `plumbline evidence set-policy` |
| Stop asking for stronger evidence | evidence | `evidence_stop_asking` | `plumbline evidence stop-asking` |
| Send evidence | Not on screen | `evidence_submit` | `plumbline evidence submit` |
| Take back that it fits | evidence | `evidence_take_back_match` | `plumbline evidence take-back-match` |
| Try the tests without the change | evidence | `evidence_try_without` | `plumbline evidence try-without` |
| Unlink check from claim | evidence | `evidence_unlink` | `plumbline evidence unlink` |
| Evidence | evidence, pulls | `evidence_view` | `plumbline evidence view` |
| Withdraw claim | evidence | `evidence_withdraw_claim` | `plumbline evidence withdraw-claim` |

## exchanges

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Correct what a word means | agents | `exchanges_explain` | `plumbline exchanges explain` |
| One exchange between agents | agents | `exchanges_get` | `plumbline exchanges get` |
| What agents told each other | agents | `exchanges_list` | `plumbline exchanges list` |
| Retell an exchange in plain words | agents | `exchanges_retell` | `plumbline exchanges retell` |

## exports

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Stop or delete export | exports | `exports_delete` | `plumbline exports delete` |
| Export | exports | `exports_get` | `plumbline exports get` |
| Exports | exports | `exports_list` | `plumbline exports list` |
| Export | exports | `exports_start` | `plumbline exports start` |

## files

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Discard upload | Not on screen | `files_discard` | `plumbline files discard` |
| File | Not on screen | `files_get` | `plumbline files get` |
| Upload file | Not on screen | `files_put` | `plumbline files put` |

## flags

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept a repaired version | agents | `flags_accept` | `plumbline flags accept` |
| Decide about a flag | agents | `flags_decide` | `plumbline flags decide` |
| Flag | agents | `flags_get` | `plumbline flags get` |
| Flags on the work of agents | agents, workflows | `flags_list` | `plumbline flags list` |
| Flags on runs | everywhere | `flags_on_runs` | `plumbline flags on-runs` |
| Change what is watched for | agents | `flags_watch` | `plumbline flags watch` |
| What is watched for | agents | `flags_watched` | `plumbline flags watched` |

## fleet

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Agree to steering | everywhere | `fleet_answer_steer` | `plumbline fleet answer-steer` |
| What it would cover | everywhere | `fleet_covers` | `plumbline fleet covers` |
| What an agent made and changed | agents | `fleet_made` | `plumbline fleet made` |
| Open work | agents | `fleet_open_work` | `plumbline fleet open-work` |
| Resume agent work | everywhere | `fleet_resume` | `plumbline fleet resume` |
| Retire agent | agents | `fleet_retire` | `plumbline fleet retire` |
| All agents | access, agents, workflows | `fleet_roster` | `plumbline fleet roster` |
| Steer agent work | everywhere | `fleet_steer` | `plumbline fleet steer` |
| Steering | agents | `fleet_steering` | `plumbline fleet steering` |
| Steered work | everywhere | `fleet_steerings` | `plumbline fleet steerings` |
| Take back what an agent did | agents | `fleet_take_back` | `plumbline fleet take-back` |

## freedom

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Let it work alone again | agents | `freedom_give` | `plumbline freedom give` |
| What it may do alone | agents | `freedom_show` | `plumbline freedom show` |
| Have it work with a person | agents | `freedom_take` | `plumbline freedom take` |

## holds

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Begin legal hold | holds | `holds_begin` | `plumbline holds begin` |
| Confirm legal hold | holds | `holds_confirm` | `plumbline holds confirm` |
| End legal hold | holds | `holds_end` | `plumbline holds end` |
| Legal holds | holds | `holds_list` | `plumbline holds list` |

## home

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Who works on what | agents, tickets | `home_agents` | `plumbline home agents` |
| Since you were away | home | `home_away` | `plumbline home away` |
| Say that you caught up | home | `home_caught_up` | `plumbline home caught-up` |
| How much needs you | home | `home_count` | `plumbline home count` |
| Look at what needs you | home | `home_look` | `plumbline home look` |
| Now | agents, chat, home | `home_show` | `plumbline home show` |

## imports

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept import | imports | `imports_accept` | `plumbline imports accept` |
| Import | imports | `imports_begin` | `plumbline imports begin` |
| Import conflicts | imports | `imports_conflicts` | `plumbline imports conflicts` |
| Import | imports | `imports_get` | `plumbline imports get` |
| What was found | imports | `imports_items` | `plumbline imports items` |
| Keep in step | imports | `imports_keep_in_step` | `plumbline imports keep-in-step` |
| Imports | imports | `imports_list` | `plumbline imports list` |
| Match person | imports | `imports_match_person` | `plumbline imports match-person` |
| Not imported | imports | `imports_missed` | `plumbline imports missed` |
| Imported from | Not on screen | `imports_of` | `plumbline imports of` |
| People in an import | imports | `imports_people` | `plumbline imports people` |
| Repeat import | imports | `imports_repeat` | `plumbline imports repeat` |
| Settle conflict | imports | `imports_settle_conflict` | `plumbline imports settle-conflict` |
| Import sources | imports | `imports_sources` | `plumbline imports sources` |
| Read import | imports | `imports_start` | `plumbline imports start` |
| Stop import | imports | `imports_stop` | `plumbline imports stop` |

## inbox

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Alert me in this browser | inbox | `inbox_add_device` | `plumbline inbox add-device` |
| What just arrived | inbox | `inbox_arrived` | `plumbline inbox arrived` |
| Bring back | inbox | `inbox_bring_back` | `plumbline inbox bring-back` |
| Change notification settings | inbox | `inbox_choose` | `plumbline inbox choose` |
| Clear | inbox | `inbox_clear` | `plumbline inbox clear` |
| Count your inbox | inbox | `inbox_count` | `plumbline inbox count` |
| Browsers that alert you | inbox | `inbox_devices` | `plumbline inbox devices` |
| Follow or mute | everywhere | `inbox_follow` | `plumbline inbox follow` |
| What you follow | inbox | `inbox_following` | `plumbline inbox following` |
| Whether you follow it | everywhere | `inbox_follows` | `plumbline inbox follows` |
| Say what you were told | Not on screen | `inbox_heard` | `plumbline inbox heard` |
| Inbox | inbox | `inbox_list` | `plumbline inbox list` |
| Put off | inbox | `inbox_put_off` | `plumbline inbox put-off` |
| Stop alerts in a browser | inbox | `inbox_remove_device` | `plumbline inbox remove-device` |
| Save for later | everywhere | `inbox_save` | `plumbline inbox save` |
| Saved | everywhere, inbox | `inbox_saved` | `plumbline inbox saved` |
| Notification settings | inbox | `inbox_settings` | `plumbline inbox settings` |
| Choose what alerts show | inbox | `inbox_show_in_alerts` | `plumbline inbox show-in-alerts` |
| Send a test alert | inbox | `inbox_test_alert` | `plumbline inbox test-alert` |
| Do not keep | everywhere | `inbox_unsave` | `plumbline inbox unsave` |
| What you were not told yet | Not on screen | `inbox_untold` | `plumbline inbox untold` |

## initiatives

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| New goal | plans | `initiatives_create` | `plumbline initiatives create` |
| Edit goal | plans | `initiatives_edit` | `plumbline initiatives edit` |
| Goal | plans | `initiatives_get` | `plumbline initiatives get` |
| Roadmap | plans | `initiatives_roadmap` | `plumbline initiatives roadmap` |

## insights

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Insights | plans | `insights_team` | `plumbline insights team` |

## intake

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add to message | tickets | `intake_add` | `plumbline intake add` |
| Public form | tickets | `intake_form` | `plumbline intake form` |
| Receive email | Not on screen | `intake_receive_mail` | `plumbline intake receive-mail` |
| Where it stands | tickets | `intake_status` | `plumbline intake status` |
| Send to team | tickets | `intake_submit` | `plumbline intake submit` |
| Tell submitter | tickets | `intake_tell` | `plumbline intake tell` |

## machines

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Attach machine | workflows | `machines_add` | `plumbline machines add` |
| Find cache | Not on screen | `machines_cache` | `plumbline machines cache` |
| Next errand | Not on screen | `machines_errand` | `plumbline machines errand` |
| Errand done | Not on screen | `machines_errand_done` | `plumbline machines errand-done` |
| Finish step | Not on screen | `machines_finish` | `plumbline machines finish` |
| Whose line is this | Not on screen | `machines_line` | `plumbline machines line` |
| Machines | workflows | `machines_list` | `plumbline machines list` |
| Preview is ready | Not on screen | `machines_ready` | `plumbline machines ready` |
| Detach machine | workflows | `machines_remove` | `plumbline machines remove` |
| Still working | Not on screen | `machines_renew` | `plumbline machines renew` |
| Say what a machine is | Not on screen | `machines_report` | `plumbline machines report` |
| Write to the log | Not on screen | `machines_say` | `plumbline machines say` |
| Secrets for a step | Not on screen | `machines_secrets` | `plumbline machines secrets` |
| Take work | Not on screen | `machines_take` | `plumbline machines take` |
| Ask the model | Not on screen | `machines_think` | `plumbline machines think` |
| What the model said | Not on screen | `machines_thought` | `plumbline machines thought` |
| Is there work | Not on screen | `machines_waiting` | `plumbline machines waiting` |

## memory

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept fact | tickets | `memory_accept` | `plumbline memory accept` |
| Still holds | tickets | `memory_confirm` | `plumbline memory confirm` |
| Correct fact | everywhere, tickets | `memory_correct` | `plumbline memory correct` |
| Saved fact | tickets | `memory_get` | `plumbline memory get` |
| Restore fact | tickets | `memory_restore` | `plumbline memory restore` |
| Retire fact | tickets | `memory_retire` | `plumbline memory retire` |
| Remember | everywhere, tickets | `memory_save` | `plumbline memory save` |
| Memory | tickets | `memory_search` | `plumbline memory search` |
| Words explained | everywhere | `memory_words` | `plumbline memory words` |

## moderation

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Block | moderation | `moderation_block` | `plumbline moderation block` |
| Let everyone take part again | moderation | `moderation_end_limit` | `plumbline moderation end-limit` |
| Who may take part | moderation | `moderation_get` | `plumbline moderation get` |
| Hide | moderation | `moderation_hide` | `plumbline moderation hide` |
| Limit who can take part | moderation | `moderation_limit` | `plumbline moderation limit` |
| Lock conversation | moderation | `moderation_lock` | `plumbline moderation lock` |
| Report | moderation | `moderation_report` | `plumbline moderation report` |
| Reports | moderation | `moderation_reports` | `plumbline moderation reports` |
| Close report | moderation | `moderation_settle` | `plumbline moderation settle` |
| Show again | moderation | `moderation_show` | `plumbline moderation show` |
| Unblock | moderation | `moderation_unblock` | `plumbline moderation unblock` |
| Unlock conversation | moderation | `moderation_unlock` | `plumbline moderation unlock` |

## moves

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Let work go on here | agents | `moves_accept` | `plumbline moves accept` |
| Do not let it go on here | agents | `moves_decline` | `plumbline moves decline` |
| Work that was sent | agents | `moves_get` | `plumbline moves get` |
| Work sent here | Not on screen | `moves_list` | `plumbline moves list` |
| What you would take | Not on screen | `moves_look` | `plumbline moves look` |
| Send work here | Not on screen | `moves_send` | `plumbline moves send` |
| Take work with you | Not on screen | `moves_take` | `plumbline moves take` |

## origin

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Where a file came from | workflows | `origin_find` | `plumbline origin find` |
| Keys for build statements | workflows | `origin_keys` | `plumbline origin keys` |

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

## overlaps

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Overlapping work | tickets | `overlaps_list` | `plumbline overlaps list` |
| Settle an overlap | home, tickets | `overlaps_settle` | `plumbline overlaps settle` |

## policy

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Policy | code, settings | `policy_get` | `plumbline policy get` |
| Set policy | settings | `policy_set` | `plumbline policy set` |

## previews

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Close preview | workflows | `previews_close` | `plumbline previews close` |
| Enter preview | Not on screen | `previews_enter` | `plumbline previews enter` |
| Preview | workflows | `previews_get` | `plumbline previews get` |
| Previews | evidence, workflows | `previews_list` | `plumbline previews list` |
| Start preview again | workflows | `previews_start_again` | `plumbline previews start-again` |

## programs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Approve program | programs | `programs_approve` | `plumbline programs approve` |
| Connected programs | programs | `programs_list` | `plumbline programs list` |
| Look up a program | programs | `programs_look_up` | `plumbline programs look-up` |
| Disconnect program | programs | `programs_remove` | `plumbline programs remove` |
| A program that asks for access | programs | `programs_review` | `plumbline programs review` |
| Allowed programs | programs | `programs_rules` | `plumbline programs rules` |
| Set allowed programs | programs | `programs_set_rules` | `plumbline programs set-rules` |

## projects

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| New project | plans | `projects_create` | `plumbline projects create` |
| Edit project | plans | `projects_edit` | `plumbline projects edit` |
| What goes first | plans | `projects_first` | `plumbline projects first` |
| Project | plans | `projects_get` | `plumbline projects get` |
| Keep the target | home, plans | `projects_keep_target` | `plumbline projects keep-target` |
| Leave out of project | plans | `projects_leave_out` | `plumbline projects leave-out` |
| Projects | documents, plans, tickets | `projects_list` | `plumbline projects list` |
| Look again later | plans | `projects_look_again` | `plumbline projects look-again` |
| No longer first | plans | `projects_not_first` | `plumbline projects not-first` |
| Post update | plans | `projects_post_update` | `plumbline projects post-update` |
| Put first | plans | `projects_put_first` | `plumbline projects put-first` |
| Take back into project | plans | `projects_take_back` | `plumbline projects take-back` |
| Tickets of project | plans | `projects_tickets` | `plumbline projects tickets` |
| Project without some tickets | plans | `projects_without` | `plumbline projects without` |

## proposals

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Break down a goal | tickets | `proposals_ask` | `plumbline proposals ask` |
| New tickets from proposal | tickets | `proposals_create` | `plumbline proposals create` |
| Drop proposal | tickets | `proposals_drop` | `plumbline proposals drop` |
| Proposal | tickets | `proposals_get` | `plumbline proposals get` |
| Proposals | tickets | `proposals_list` | `plumbline proposals list` |
| Write proposal | tickets | `proposals_write` | `plumbline proposals write` |

## providers

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Connect model provider | agents, home | `providers_connect` | `plumbline providers connect` |
| Disconnect model provider | agents | `providers_disconnect` | `plumbline providers disconnect` |
| Model providers | agents | `providers_list` | `plumbline providers list` |
| Choose what uses models | agents | `providers_set_use` | `plumbline providers set-use` |
| Try model provider | agents | `providers_try` | `plumbline providers try` |
| Agents that need a provider | agents | `providers_used_by` | `plumbline providers used-by` |
| What uses models | agents | `providers_uses` | `plumbline providers uses` |

## pulls

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept commits from outside | pulls | `pulls_accept_content` | `plumbline pulls accept-content` |
| Accept change to rules | Not on screen | `pulls_accept_rules` | `plumbline pulls accept-rules` |
| Apply suggestion | pulls | `pulls_apply_suggestions` | `plumbline pulls apply-suggestions` |
| Approve | home, pulls | `pulls_approve` | `plumbline pulls approve` |
| Ask for review | pulls | `pulls_ask_review` | `plumbline pulls ask-review` |
| Merge when ready | pulls | `pulls_auto_merge` | `plumbline pulls auto-merge` |
| What became of branches | code, pulls | `pulls_branches` | `plumbline pulls branches` |
| Bring up to date | pulls | `pulls_catch_up` | `plumbline pulls catch-up` |
| Changed files | pulls | `pulls_changes` | `plumbline pulls changes` |
| Checks | pulls | `pulls_checks` | `plumbline pulls checks` |
| Close | pulls | `pulls_close` | `plumbline pulls close` |
| Comment | pulls | `pulls_comment` | `plumbline pulls comment` |
| Commits | pulls | `pulls_commits` | `plumbline pulls commits` |
| Conflicts | pulls | `pulls_conflicts` | `plumbline pulls conflicts` |
| New pull request | pulls | `pulls_create` | `plumbline pulls create` |
| Changed lines | agents, pulls | `pulls_diff` | `plumbline pulls diff` |
| Drop a kept comment | pulls | `pulls_drop_comment` | `plumbline pulls drop-comment` |
| Edit pull request | home, pulls | `pulls_edit` | `plumbline pulls edit` |
| Pull request | agents, everywhere, pulls, queue | `pulls_get` | `plumbline pulls get` |
| Ask an agent | pulls | `pulls_hand_over` | `plumbline pulls hand-over` |
| Ask for what is not shown | pulls | `pulls_have_shown` | `plumbline pulls have-shown` |
| History | pulls | `pulls_history` | `plumbline pulls history` |
| Keep for your review | pulls | `pulls_keep_comment` | `plumbline pulls keep-comment` |
| Comments you kept | pulls | `pulls_kept_comments` | `plumbline pulls kept-comments` |
| Pull requests | code, evidence, pulls, queue, tickets | `pulls_list` | `plumbline pulls list` |
| Mark as viewed | pulls | `pulls_mark_viewed` | `plumbline pulls mark-viewed` |
| Merge | pulls | `pulls_merge` | `plumbline pulls merge` |
| Show to everyone | pulls | `pulls_promote_comment` | `plumbline pulls promote-comment` |
| Mark ready | pulls | `pulls_ready` | `plumbline pulls ready` |
| Review without a verdict | pulls | `pulls_remark` | `plumbline pulls remark` |
| Remove policy for merging without a person | code | `pulls_remove_unattended` | `plumbline pulls remove-unattended` |
| Reopen | pulls | `pulls_reopen` | `plumbline pulls reopen` |
| Reopen | pulls | `pulls_reopen_thread` | `plumbline pulls reopen-thread` |
| Request changes | home, pulls | `pulls_request_changes` | `plumbline pulls request-changes` |
| Requests to agents | pulls | `pulls_requests` | `plumbline pulls requests` |
| Resolve | pulls | `pulls_resolve_thread` | `plumbline pulls resolve-thread` |
| Revert | home, pulls | `pulls_revert` | `plumbline pulls revert` |
| Say what you were unsure of | pulls | `pulls_say_unsure` | `plumbline pulls say-unsure` |
| Set review aside | pulls | `pulls_set_aside_review` | `plumbline pulls set-aside-review` |
| Share reviews in a team | pulls | `pulls_set_team_reviews` | `plumbline pulls set-team-reviews` |
| Set policy for merging without a person | agents, code | `pulls_set_unattended` | `plumbline pulls set-unattended` |
| Settle assumption | agents, pulls | `pulls_settle_assumption` | `plumbline pulls settle-assumption` |
| Settle conflicts | pulls | `pulls_settle_conflicts` | `plumbline pulls settle-conflicts` |
| Stack | pulls | `pulls_stack` | `plumbline pulls stack` |
| Suggest reviewers | pulls | `pulls_suggest_reviewers` | `plumbline pulls suggest-reviewers` |
| Take request back | pulls | `pulls_take_back` | `plumbline pulls take-back` |
| How a team shares reviews | pulls | `pulls_team_reviews` | `plumbline pulls team-reviews` |
| Pull request templates | code, pulls | `pulls_templates` | `plumbline pulls templates` |
| Comments | pulls | `pulls_threads` | `plumbline pulls threads` |
| Test with the latest version | pulls | `pulls_try_merge` | `plumbline pulls try-merge` |
| Try a policy | code | `pulls_try_unattended` | `plumbline pulls try-unattended` |
| Merging without a person | code | `pulls_unattended` | `plumbline pulls unattended` |
| Mark as draft | pulls | `pulls_unready` | `plumbline pulls unready` |
| Versions | pulls | `pulls_versions` | `plumbline pulls versions` |
| Files you viewed | pulls | `pulls_viewed` | `plumbline pulls viewed` |
| Whether it merges by itself | Not on screen | `pulls_why_unattended` | `plumbline pulls why-unattended` |

## questions

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Ask a question | code | `questions_ask` | `plumbline questions ask` |
| Close question | code | `questions_close` | `plumbline questions close` |
| Question | chat, code | `questions_get` | `plumbline questions get` |
| Questions | code | `questions_list` | `plumbline questions list` |
| Make a ticket of a question | code | `questions_make_ticket` | `plumbline questions make-ticket` |
| Mark as the answer | chat | `questions_mark_answer` | `plumbline questions mark-answer` |
| Where questions are asked | code | `questions_place` | `plumbline questions place` |
| Rename question | code | `questions_rename` | `plumbline questions rename` |
| Open question again | code | `questions_reopen` | `plumbline questions reopen` |
| Take questions | code | `questions_set_place` | `plumbline questions set-place` |

## queue

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add to merge queue | pulls, queue | `queue_add` | `plumbline queue add` |
| Allow one more try | queue | `queue_allow_try` | `plumbline queue allow-try` |
| Queue entry | queue | `queue_entry` | `plumbline queue entry` |
| Freeze merging | queue | `queue_freeze` | `plumbline queue freeze` |
| Merge queue | queue | `queue_get` | `plumbline queue get` |
| Queue history | queue | `queue_history` | `plumbline queue history` |
| Let agents pause again | queue | `queue_let_agents_pause` | `plumbline queue let-agents-pause` |
| Accept lost tests | queue | `queue_let_cases_go` | `plumbline queue let-cases-go` |
| Merge queues | queue | `queue_list` | `plumbline queue list` |
| Queue measures | queue | `queue_measures` | `plumbline queue measures` |
| Pause merge queue | queue | `queue_pause` | `plumbline queue pause` |
| Try another priority | queue | `queue_preview` | `plumbline queue preview` |
| Change queue priority | queue | `queue_prioritize` | `plumbline queue prioritize` |
| Remove from merge queue | queue | `queue_remove` | `plumbline queue remove` |
| Resume merge queue | queue | `queue_resume` | `plumbline queue resume` |
| Change queue settings | queue | `queue_set` | `plumbline queue set` |
| End freeze | queue | `queue_thaw` | `plumbline queue thaw` |

## recurring

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Repeating ticket | tickets | `recurring_get` | `plumbline recurring get` |
| Repeating tickets | tickets | `recurring_list` | `plumbline recurring list` |
| Stop repeating | tickets | `recurring_remove` | `plumbline recurring remove` |
| Repeat a ticket | tickets | `recurring_save` | `plumbline recurring save` |

## rules

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Agree to a proposed rule | agents | `rules_agree` | `plumbline rules agree` |
| Change a proposed rule | Not on screen | `rules_amend` | `plumbline rules amend` |
| Answer a question about a rule | agents | `rules_answer` | `plumbline rules answer` |
| Confirm a rule | agents | `rules_confirm` | `plumbline rules confirm` |
| Decline a proposed rule | agents | `rules_decline` | `plumbline rules decline` |
| One rule | agents | `rules_get` | `plumbline rules get` |
| Rules | agents | `rules_list` | `plumbline rules list` |
| Propose a rule | Not on screen | `rules_propose` | `plumbline rules propose` |
| Question a rule | agents | `rules_question` | `plumbline rules question` |

## runs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cancel run | agents, workflows | `runs_cancel` | `plumbline runs cancel` |
| Why it failed | pulls, workflows | `runs_explain` | `plumbline runs explain` |
| Files of a run | workflows | `runs_files` | `plumbline runs files` |
| Run | agents, workflows | `runs_get` | `plumbline runs get` |
| Who can fix it | workflows | `runs_helpers` | `plumbline runs helpers` |
| Runs | tickets, workflows | `runs_list` | `plumbline runs list` |
| Log | workflows | `runs_log` | `plumbline runs log` |
| What a run made | workflows | `runs_made` | `plumbline runs made` |
| Open terminal | workflows | `runs_open_terminal` | `plumbline runs open-terminal` |
| Pause run | agents, workflows | `runs_pause` | `plumbline runs pause` |
| Say what happened | workflows | `runs_record_step` | `plumbline runs record-step` |
| Run again | agents, workflows | `runs_rerun` | `plumbline runs rerun` |
| Resume run | agents, workflows | `runs_resume` | `plumbline runs resume` |

## search

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Answer | search | `search_answer` | `plumbline search answer` |
| Ask a question | search | `search_ask` | `plumbline search ask` |
| Search everything | everywhere, search | `search_find` | `plumbline search find` |
| Already written about it | everywhere | `search_known` | `plumbline search known` |
| Where words come from | everywhere | `search_origin` | `plumbline search origin` |
| Your questions | everywhere, search | `search_questions` | `plumbline search questions` |
| Suggest an action | search | `search_suggest` | `plumbline search suggest` |
| Suggested action | search | `search_suggestion` | `plumbline search suggestion` |

## secrets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Secrets | workflows | `secrets_list` | `plumbline secrets list` |
| Remove secret | workflows | `secrets_remove` | `plumbline secrets remove` |
| Save secret | workflows | `secrets_set` | `plumbline secrets set` |

## security

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Advisories | code | `security_advisories` | `plumbline security advisories` |
| Advisory | code | `security_advisory` | `plumbline security advisory` |
| Close private report | code | `security_close_report` | `plumbline security close-report` |
| Edit private report | code | `security_edit_report` | `plumbline security edit-report` |
| Private report | code | `security_get` | `plumbline security get` |
| Do not publish by itself | code | `security_hold_advisory` | `plumbline security hold-advisory` |
| Let someone in | code | `security_let_in` | `plumbline security let-in` |
| Publish advisory | code | `security_publish_advisory` | `plumbline security publish-advisory` |
| Open report again | code | `security_reopen_report` | `plumbline security reopen-report` |
| Report a vulnerability | code | `security_report` | `plumbline security report` |
| Private reports | code | `security_reports` | `plumbline security reports` |
| Choose how you are thanked | code | `security_set_credit` | `plumbline security set-credit` |
| Start the fix | code | `security_start_fix` | `plumbline security start-fix` |
| Withdraw advisory | code | `security_withdraw_advisory` | `plumbline security withdraw-advisory` |
| Write advisory | code | `security_write_advisory` | `plumbline security write-advisory` |

## settings

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Settings | everywhere, settings | `settings_list` | `plumbline settings list` |

## spotchecks

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Spot check | Not on screen | `spotchecks_get` | `plumbline spotchecks get` |
| Spot checks | agents | `spotchecks_list` | `plumbline spotchecks list` |
| Say what you think of it | agents | `spotchecks_look` | `plumbline spotchecks look` |
| How much is checked | agents | `spotchecks_policies` | `plumbline spotchecks policies` |
| Set how much is checked | agents | `spotchecks_set_policy` | `plumbline spotchecks set-policy` |

## start

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| First steps | start | `start_get` | `plumbline start get` |
| Make sample project | start | `start_make_sample` | `plumbline start make-sample` |
| Remove sample project | start | `start_remove_sample` | `plumbline start remove-sample` |

## status

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Status | status | `status_get` | `plumbline status get` |

## targets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Targets | agents, workflows | `targets_list` | `plumbline targets list` |
| Remove target | workflows | `targets_remove` | `plumbline targets remove` |
| Save target | workflows | `targets_set` | `plumbline targets set` |

## teams

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Change team workflow | plans, tickets | `teams_set_workflow` | `plumbline teams set-workflow` |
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
| Assign test | workflows | `tests_assign` | `plumbline tests assign` |
| History of a test | workflows | `tests_history` | `plumbline tests history` |
| Test results | workflows | `tests_results` | `plumbline tests results` |
| Set test aside | workflows | `tests_set_aside` | `plumbline tests set-aside` |
| Count test again | workflows | `tests_take_back` | `plumbline tests take-back` |
| Unreliable tests | workflows | `tests_unreliable` | `plumbline tests unreliable` |

## tickets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| What an agent can do | agents | `tickets_abilities` | `plumbline tickets abilities` |
| Accept text | tickets | `tickets_accept` | `plumbline tickets accept` |
| Say what it asks for is right | everywhere | `tickets_agree` | `plumbline tickets agree` |
| Change many tickets | tickets | `tickets_apply` | `plumbline tickets apply` |
| Before you give it | tickets | `tickets_before_giving` | `plumbline tickets before-giving` |
| What a change brought | pulls | `tickets_brought_by` | `plumbline tickets brought-by` |
| Say what an agent can do | agents | `tickets_can_do` | `plumbline tickets can-do` |
| Cancel ticket | tickets | `tickets_cancel` | `plumbline tickets cancel` |
| What may have brought it | tickets | `tickets_causes` | `plumbline tickets causes` |
| Take ticket | tickets | `tickets_claim` | `plumbline tickets claim` |
| Take next ticket | Not on screen | `tickets_claim_next` | `plumbline tickets claim-next` |
| It is done | tickets | `tickets_confirm` | `plumbline tickets confirm` |
| Conflicts | tickets | `tickets_conflicts` | `plumbline tickets conflicts` |
| Starting context | tickets | `tickets_context` | `plumbline tickets context` |
| New ticket | pulls, tickets, workflows | `tickets_create` | `plumbline tickets create` |
| Finish | home, tickets | `tickets_finish` | `plumbline tickets finish` |
| Needs someone now | tickets | `tickets_flagged` | `plumbline tickets flagged` |
| Agents without work | agents | `tickets_free_agents` | `plumbline tickets free-agents` |
| Ticket | agents, chat, everywhere, pulls, tickets, workflows | `tickets_get` | `plumbline tickets get` |
| Give to an agent | agents, home, tickets | `tickets_give` | `plumbline tickets give` |
| Give out tickets | agents, home | `tickets_give_out` | `plumbline tickets give-out` |
| Repository guidance | Not on screen | `tickets_guidance` | `plumbline tickets guidance` |
| Hand back for review | tickets | `tickets_hand_back` | `plumbline tickets hand-back` |
| Ticket history | tickets | `tickets_history` | `plumbline tickets history` |
| Let agents go on until a time | agents | `tickets_keep_on` | `plumbline tickets keep-on` |
| Take no more tickets | agents | `tickets_keep_on_no_more` | `plumbline tickets keep-on-no-more` |
| Labels | agents, code, tickets, workflows | `tickets_labels` | `plumbline tickets labels` |
| Tickets like this | tickets | `tickets_like` | `plumbline tickets like` |
| Link tickets | tickets | `tickets_link` | `plumbline tickets link` |
| Tickets | tickets, workflows | `tickets_list` | `plumbline tickets list` |
| Move to another team | tickets | `tickets_move` | `plumbline tickets move` |
| Say what brought it | tickets | `tickets_name_cause` | `plumbline tickets name-cause` |
| Write note | tickets | `tickets_note` | `plumbline tickets note` |
| Notes | tickets | `tickets_notes` | `plumbline tickets notes` |
| Get tickets for offline use | Not on screen | `tickets_pull` | `plumbline tickets pull` |
| Put off | tickets | `tickets_put_off` | `plumbline tickets put-off` |
| Ready work | tickets | `tickets_ready` | `plumbline tickets ready` |
| Release | tickets | `tickets_release` | `plumbline tickets release` |
| Renew hold | Not on screen | `tickets_renew` | `plumbline tickets renew` |
| Reopen | plans, tickets | `tickets_reopen` | `plumbline tickets reopen` |
| Set labels of a repository | code | `tickets_set_labels` | `plumbline tickets set-labels` |
| Change status | tickets | `tickets_set_status` | `plumbline tickets set-status` |
| Settle conflict | tickets | `tickets_settle_conflict` | `plumbline tickets settle-conflict` |
| These tickets | plans | `tickets_some` | `plumbline tickets some` |
| Suggestions | tickets | `tickets_suggest` | `plumbline tickets suggest` |
| Summarize ticket | tickets | `tickets_summarize` | `plumbline tickets summarize` |
| Send offline edits | Not on screen | `tickets_sync` | `plumbline tickets sync` |
| Take over | tickets | `tickets_take_over` | `plumbline tickets take-over` |
| Remove link | tickets | `tickets_unlink` | `plumbline tickets unlink` |
| Edit ticket | agents, everywhere, tickets | `tickets_update` | `plumbline tickets update` |
| Who can do it | agents | `tickets_who_can` | `plumbline tickets who-can` |
| Why not ready | tickets | `tickets_why` | `plumbline tickets why` |
| What ticket asked for before | tickets | `tickets_wordings` | `plumbline tickets wordings` |

## trace

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Trace | everywhere | `trace_show` | `plumbline trace show` |

## trouble

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Agents in each other's way, one case | agents | `trouble_get` | `plumbline trouble get` |
| Say what you read of it | activity | `trouble_heard` | `plumbline trouble heard` |
| Agents in each other's way | agents | `trouble_list` | `plumbline trouble list` |
| What a person settled for you | Not on screen | `trouble_mine` | `plumbline trouble mine` |
| Tell these agents what to do | agents | `trouble_settle` | `plumbline trouble settle` |

## usage

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Costs | plans, workflows | `usage_costs` | `plumbline usage costs` |
| This cost is expected | activity, agents, home | `usage_expected` | `plumbline usage expected` |
| Usage | workflows | `usage_get` | `plumbline usage get` |
| Costs far more than usual | agents | `usage_jumps` | `plumbline usage jumps` |

## views

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| View | tickets | `views_get` | `plumbline views get` |
| Graph of tickets | tickets | `views_graph` | `plumbline views graph` |
| Views | plans, tickets | `views_list` | `plumbline views list` |
| Pin view | tickets | `views_pin` | `plumbline views pin` |
| Remove view | tickets | `views_remove` | `plumbline views remove` |
| Save view | tickets | `views_save` | `plumbline views save` |
| Look at tickets | plans, tickets | `views_show` | `plumbline views show` |

## wish

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Work without a wish | agents, everywhere | `wish_astray` | `plumbline wish astray` |
| Whose wish this is | everywhere | `wish_show` | `plumbline wish show` |
| I want this | everywhere, pulls | `wish_want` | `plumbline wish want` |

## work

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cancel lengthy work | activity | `work_cancel` | `plumbline work cancel` |
| Lengthy work | activity | `work_get` | `plumbline work get` |
| All lengthy work | activity | `work_list` | `plumbline work list` |

## workbenches

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Allow secret in workbenches | workflows | `workbenches_allow_secret` | `plumbline workbenches allow-secret` |
| Workbenches | workflows | `workbenches_list` | `plumbline workbenches list` |
| Open workbench | workflows | `workbenches_open` | `plumbline workbenches open` |
| Remove workbench | workflows | `workbenches_remove` | `plumbline workbenches remove` |
| Secrets in workbenches | workflows | `workbenches_secrets` | `plumbline workbenches secrets` |
| Take secret away | workflows | `workbenches_take_secret` | `plumbline workbenches take-secret` |

## workflows

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Accept workflow | workflows | `workflows_accept` | `plumbline workflows accept` |
| Allow publishing | everywhere | `workflows_allow_publishing` | `plumbline workflows allow-publishing` |
| Check a workflow | workflows | `workflows_check` | `plumbline workflows check` |
| Convert workflows | workflows | `workflows_convert` | `plumbline workflows convert` |
| Decline change | workflows | `workflows_decline` | `plumbline workflows decline` |
| Workflow | agents, workflows | `workflows_get` | `plumbline workflows get` |
| What it considered | workflows | `workflows_history` | `plumbline workflows history` |
| Workflows in code | workflows | `workflows_in_code` | `plumbline workflows in-code` |
| How workflows are written | workflows | `workflows_language` | `plumbline workflows language` |
| Workflows | access, agents, everywhere, plans, workflows | `workflows_list` | `plumbline workflows list` |
| Past events for a test | workflows | `workflows_past` | `plumbline workflows past` |
| Pause workflow | agents, workflows | `workflows_pause` | `plumbline workflows pause` |
| What fails now | workflows | `workflows_problems` | `plumbline workflows problems` |
| What it can prove | workflows | `workflows_proofs` | `plumbline workflows proofs` |
| Propose checks | workflows | `workflows_propose` | `plumbline workflows propose` |
| Allowed publishing | everywhere | `workflows_publishing` | `plumbline workflows publishing` |
| Receive a web request | Not on screen | `workflows_receive` | `plumbline workflows receive` |
| Remove workflow | workflows | `workflows_remove` | `plumbline workflows remove` |
| Replay event | workflows | `workflows_replay` | `plumbline workflows replay` |
| Ask for a second person | workflows | `workflows_review` | `plumbline workflows review` |
| Change a workflow as data | workflows | `workflows_rewrite` | `plumbline workflows rewrite` |
| Save workflow | workflows | `workflows_save` | `plumbline workflows save` |
| Start | workflows | `workflows_start` | `plumbline workflows start` |
| Take over | workflows | `workflows_take_over` | `plumbline workflows take-over` |
| Take over all | access | `workflows_take_over_all` | `plumbline workflows take-over-all` |
| Tests of a workflow | workflows | `workflows_tests` | `plumbline workflows tests` |
| Test workflow | workflows | `workflows_try` | `plumbline workflows try` |
| Turn on | workflows | `workflows_turn_on` | `plumbline workflows turn-on` |
| Versions | agents, workflows | `workflows_versions` | `plumbline workflows versions` |
| Why it did or did not start | Not on screen | `workflows_why` | `plumbline workflows why` |

## Left to a person

An agent cannot do these. It is told what is needed and given a link for the person.

- Enter or set up a person's own sign-in: a password, passkey, or second factor.
- See the value of a new access token. Whoever creates a token makes its secret, and Plumbline never has it.
- Answer access review. Confirms that someone or something keeps its access, or ends it at once. Nobody confirms their own access, unless there is no one else.
- Delete organization. Deletes the organization with everything in it. It stops at once for everyone. An owner can restore it for 30 days with `account.restore_organization`. Then all of it is erased for good. Export what you want to keep first. Only an owner can do this.
- Let access tokens work longer. Lets access tokens of yours, or of agents you answer for or decide about for someone who is away, work longer with the same secret, so nothing changes in the programs that use them. That also works for a week after they ran out. They can do no more than before.
- Let access tokens run out. Says that access tokens of yours, or of agents you answer for or decide about for someone who is away, may run out when their time is over. The inbox no longer asks about them. Until then they go on working.
- Let the provider manage members. Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it.
- Set when access is reviewed. Decides how often access is reviewed, what is reviewed, and whether what nobody confirms in time ends. The last owner never loses access that way.
- Set up single sign-on. Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it.
- Delete your account. Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name.
- Remove email address. Takes an address off your account. One has to stay, for getting the account back.
- Remove passkey. Stops a passkey from signing you in.
- Remove password. Stops your password from signing you in.
- Get a new recovery code. Replaces the code that gives you your account back if you lose every other way in.
- Remove an agent program. Agents cannot begin work with it any more. What is under way goes on.
- Choose an agent program. Lets agents work with a program of your own, such as a command line coding agent, in place of the built-in one. You choose its exact version, and it stays at that until a person chooses another. Only a person who manages the organization can do this.
- Accept what an agent remembers. Says that something an agent learned from outside can be relied on. Until a person does this, trusted runs do not use it.
- Apply improvement. Puts a proposed change to an agent or a workflow in force, exactly as it was compared with the version there is. All tasks of the comparison have to be over, and what it changes must not have changed since.
- Hand its machine back. Closes the terminal on an agent's machine. The agent is told that you were there, and goes on.
- Propose an improvement to a workflow. Has a model read what went wrong in the latest runs of a workflow and propose a change to its text. Read it with agents.get_draft. Nothing changes: give the draft to agents.compare_workflow to have it do past runs again beside the version in force, and a person decides then.
- Judge a task. Says which version did a task better, after reading what both did. That counts instead of how the agents say it went.
- Let agent go on. Ends every pause of this agent that someone set by hand. If something else holds it, such as nobody answering for it or an agent that added it, it stays paused, and the answer says so.
- Take over its machine. Opens a terminal on the machine that an agent works on now, with its files and its network. The agent waits until you hand it back. Its access is not there, and no secrets are. What is typed and shown is kept in the log of its step.
- Take over agent. Accepts an agent as it stands. The agents that added or changed it do not count any more, so it no longer pauses with them or spends from their budgets. From then on it can do at most what you can do now.
- Set what an agent asks first. Says which steps this one agent takes only after a person approved exactly that, wherever it works. Only a person who answers for the agent, or who manages the organization, can do this.
- Set which agents ask first. Says for one kind of step which agents take it only after a person approved exactly that, and which decide by themselves. What else each of them asks first stays. Only a person who answers for all of these agents, or who manages the organization, can do this.
- Set what new agents ask first. Says which steps an agent takes only after a person approved exactly that, from the day it is added. Agents that are there already do not change. Whoever answers for a new agent can change it for that one. Only a person who manages the organization can do this.
- Set which actions need approval. Says which actions of agents and programs wait until a person has approved exactly that action. Only a person who manages the place can do this.
- Let it pass on, or not. Lets your own agent send exactly this text to where it says, or not. From then on it can send words that you wrote yourself to that place without asking.
- Get an agent of your own. Makes an agent that works for you, and opens the direct conversation with it. It reads what the organization can read and changes nothing by itself. It hands work to other agents and workflows, and asks you before words go to a place for the first time.
- Let your own agent go. Ends the agent that works for you. What it has under way stops, what others do for it goes on, and the conversation stays for you to read. Nobody else can take it over.
- Set the rule for agents of one's own. Lets people have an agent of their own, up to an amount a month, or not. Turned off, those there are wait until it is on again. Only a person can set it. Anyone else can propose it with `rules.propose`.
- Accept change to rules. Accepts exactly one change to a file that decides what automation may do, such as a workflow that asks for more than it had. A person who manages the repository has to do this. Until then the earlier version stays in force.
- Transfer repository. Makes a code with which someone in another organization can take a repository over, within 7 days. Once they do, it is theirs: code, branches, releases and rules move, old addresses lead there, and nobody here can change it. Pull requests and tickets stay here, and open pull requests are closed.
- Remove branch rule. Ends a rule, with a reason. The branches it covered can then change without it. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.
- Set branch rule. Adds a rule for branches, or changes one, with a reason. All rules that cover a branch apply together. Only a person can do this. Anyone else can propose it with `rules.propose`.
- Take over repository. Brings a repository here from another organization, with the code that someone who manages it there gave you. You manage it, and only those you invite see it. Its workflows start only once someone accepts them. Look at code.arrivals to see when it is here.
- Change a correction. Gives a correction another text, also where it is kept and in what was put right because of it. In the guidance of a repository that is another pull request. Needs the right to change that place, or to have proposed it if nobody agreed yet.
- Keep a correction. Agrees to exactly this text and puts it where you say: what the agent remembers, its instructions, for every agent of a team or of the organization, or the guidance of a repository, which opens a pull request. Needs the right to change that place.
- Retire a correction. Ends a correction, with a reason, and takes it out where it is kept. In the guidance of a repository that is a pull request. Also declines one that nobody agreed to yet. It stays on record.
- Say what is right, everywhere. Says once what holds instead of something that agents took for granted. Of what you choose, merged changes are repaired by the agents that made them, open pull requests go back to their authors, tickets that agents hold ask for it, and agents remember it instead. It can be kept for all that begins later. Needs write access to each.
- Let a workflow write to customers. Allows a workflow to send messages to customers without a person looking at each, or no longer. Everything it sends is on the customer's page.
- Set a standing answer. Says yes in advance to a kind of question, within limits: which action, where, how much, and until when. Questions that would do exactly that are then settled without asking anyone, each one is recorded, and the run that asked is held to the limits. Changing one ends what it let runs do so far. An agent that works from outside has no run to hold, so its questions go to a person.
- Approve deployment. Approves or refuses exactly this deployment: its version, its target, and the parts it goes out in.
- Agree to a change of direction. Makes it happen, for everything that you may change yourself. The rest waits for someone who may. Agents at work are told, and go on, stop or start over as agreed. Refused if anything is not as you were shown, and says what.
- Correct what a word means. Corrects how a retelling explains a word that agents made up. It stays when the exchange is retold again.
- Export. Puts all data of the organization, or all that is your own, into one archive in open formats, to download. For the organization you have to be an administrator.
- Accept a repaired version. After a flag was a problem: says that this version of what came of the work is repaired, so that it can go out. It has to be later than any that was there when it was called a problem. Any other version stays held.
- Decide about a flag. Closes a flag as harmless or as a problem, with a reason, or several flags that the same is true of. It can be decided again later, and every decision stays on record.
- Change what is watched for. Turns kinds of flags on or off, and says whether what came of flagged work waits until a person has looked. Only a person who manages the organization can do this.
- Retire agent. Ends an agent for good. Its access and tokens end at once, its tasks are stopped, and its open work goes to whoever you name. What it did stays, and its name is not used again. Only a person can do it: whoever answers for the agent, or manages members.
- Let it work alone again. Lets a policy hold for an agent again, after its results took it out or its model, instructions or tools changed. Counting starts anew. The policy itself stays as it is. Only a person who manages the place can do this.
- Begin legal hold. From now on, keeps what a member wrote, or what is in a place, although someone deletes or changes it or its time is over. To everyone else it still looks deleted. Nobody is told but the owners. What was deleted before cannot be brought back.
- Confirm legal hold. Says that a legal hold is still needed, and why. Its owners are asked again after the same time.
- End legal hold. Ends a legal hold. What it kept is erased for good, unless another hold keeps it too. That there was a hold stays on record.
- Accept import. Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote, which leaves out code. All of it includes branches, tags and pull requests that merged, but not the commits of others, which are accepted by approving them. What others changed since is not included.
- Keep in step. Keeps an import and the service it came from in step, in both directions, about once a minute: what changes there changes here, and what changes here is changed there with the key of the import. A field that changed on both sides waits for someone to decide. For GitHub, Linear and Jira.
- Let work go on here. Has an agent here go on with work that your client sent, exactly as you read it. The hold on its ticket goes to that agent.
- Set policy. Says what is allowed at most, in the whole organization or in one repository or team. It holds at once, for what is there already too. A place cannot allow more than the organization does. Rules for branches everywhere are set with `code.set_rule`. Only a person can do this. Anyone else can propose it with `rules.propose`.
- Keep the target. Says that a project keeps its target although it will be late, so that it no longer needs whoever leads it. Everyone still sees that it is late. It comes back only if the project gets much later or its target changes. Only a person can do it.
- Look again later. Says that it is too early to tell whether the goal of a project is reached, and on which day to look again. Until then nobody is asked. On that day whoever leads the project is asked, and an agent that you name looks it up and says what it found. Only a person can do it.
- No longer first. Has agents take tickets by their priority again, whichever project they belong to. Nobody has to drop what they hold. Only a person can do it.
- Put first. Has agents take the tickets of a project, and what those wait on, before others of its teams. Priorities stay as they are, tickets added later count too, and urgent work still goes ahead. Nobody has to drop what they hold. Only a person can do it.
- Accept commits from outside. Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets.
- Accept change to rules. Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository.
- Ask for what is not shown. Sends a pull request back to its author, because nothing shows that it does what these criteria of its tickets ask for. An agent of Plumbline goes on with it by itself. It cannot merge until something shows them, or you say that they may stay open or approve it with its new commits. Takes a person who can write to the tickets.
- Show to everyone. Puts a comment by a program or agent among those of people, with your name on it.
- Remove policy for merging without a person. Ends a policy. What waits to merge because of it waits for a person again. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.
- Set policy for merging without a person. Lets changes merge with no person involved, within limits on what they touch, how large and risky they are, their evidence, and who made them. It takes away nothing that the branch asks for. Try it first: a preview says what it means. Only a person can set it. Anyone else can propose it with `rules.propose`.
- Settle assumption. Says whether something the author assumed is right. The ticket then says so too, and a correction becomes one of its acceptance criteria and sends the pull request back to its author. Takes a person who can write to the ticket.
- Agree to a proposed rule. Makes a proposed rule count from now on, exactly as you read it. Refused if its text changed since, or the rule that it changes did.
- Confirm a rule. Says that a rule should stay as it is, and that you stand behind it from now on. For rules whose person is gone, and those that were brought in without a reason.
- Say what happened. For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.
- Publish advisory. Says in public what is affected, how badly, and which version fixes it, now or in the moment in which the fix merges. Everyone who can read the repository can read it, and repositories that use the package are told, also those whose people cannot read this one. Only a person who manages the repository can do this.
- Withdraw advisory. Says that an advisory was a mistake, with the reason. It stays readable, and no repository is told to change anything because of it any more. Only a person who manages the repository can do this.
- Say what you think of it. Says whether you would have accepted work that was picked for a spot check, and why if not. It changes nothing about the work. To take it back, revert it. To have the agent do it differently, correct it for good.
- Set how much is checked. Has a share of the work that no person looked at picked at random, for a person to look at afterwards. Riskier work is picked at least as often. Give 0 to stop. Only a person can set it. Anyone else can propose it with `rules.propose`.
- Say what it asks for is right. An agent or a program changed what a person had asked for in this ticket, and you say that it is right as it is now. To have something back instead, write it again with tickets.update. Only a person with write access does this.
- It is done. Says that tickets an agent finished are done as they are, when only the agent says so, when it says that something is left, or when something that they were built on was opened again. Nobody is asked about them any more. Only a person can say so. If something has to be done after all, use tickets.reopen.
- Let agents go on until a time. Lets agents take the next ready ticket of a team by themselves whenever they have nothing left to do, until the time you set. Work that waits for a look or for an answer does not hold them up. Each ticket is given in your name, so you hear what comes of it. An agent gets only what it can do (`tickets.can_do`). They leave out tickets that an agent stopped at and those whose text came from outside, and tickets with nearly the same title as one that someone has already. An agent that leaves two in a row takes no more. Only a person can do it.
- Tell these agents what to do. Tells the agents involved, such as which of two results stands or that something is no rule, and ends this. Each gets it with the next thing it does here, and as a direct message from you. If it shows again, it is listed again.
- This cost is expected. Says that an agent or workflow is meant to cost as much as it does now. Nobody is told again unless a day costs twice as much as the dearest one so far, or four weeks have passed. Only a person can do it.
- Allow secret in workbenches. Lets one person have a secret in their workbenches in a repository. They will be able to read its value, and so will every program that runs there. Takes a person who manages the repository and the secret, signed in themselves.
- Accept workflow. Accepts a change to a workflow that waits, and until then the earlier version runs. Where nothing waits, it accepts the version in force as it stands: the agents and people who made it no longer limit it, and what you may do at this moment does.
- Confirm what a policy reserves for a person.

## Addresses that are not operations

| Address | What it is | What an agent uses |
|---|---|---|
| `/mcp/{org}` | Model Context Protocol. | This is how agents reach every operation. |
| `/api/v1/{org}/follow` | What happens, as it happens, for keeping a page current. | Follow a resource with subscriptions/listen. |
| `/api/catalog` | Every operation and event. | tools/list and resources/templates/list. |
| `/api/catalog/{area}` | The operations of one area, for a program that carries out one command. | tools/list with the areas it wants in the address. |
| `/api/openapi.json` | The HTTP API in the form that tools for programmers read. | tools/list, which describes the same operations. |
| `/files/{org}` | Takes a file of any size. | files_put for up to 2 MB. For more, this same address with the agent's access token. |
| `/files/{org}/{file}` | Gives a file, or a part of it. | files_get for up to 2 MB. For more, this same address with the agent's access token. |
| `/exports/{org}/{export}` | Gives an export as one archive, or a part of it. | This same address with the access token of whoever asked for the export. exports_get says when it is ready. |
| `/unpushed/{org}/{workbench}` | Gives whoever opened a workbench what they had not pushed from it, as a Git bundle. | Agents open no workbenches, so there is nothing for them here. |
| `/raw/{org}/{repo}/{*path}` | Gives a file as it is in a repository. | code_file, or this same address with the agent's access token. |
| `/hooks/{org}/{workflow}/{name}` | Another service starts a workflow with a web request it signs. | Start the workflow yourself with runs_start. This is for services that can only send web requests. |
| `/connections/{org}/{connection}` | A connected service says that something happened there. It signs what it sends. | Only the service itself can sign it. An agent reads what arrived with connections_get. |
| `/machines/{org}/files` | A machine keeps a file or cache of the step it is running. | Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run. |
| `/machines/{org}/files/{file}` | A machine gets a file or cache that its step uses. | Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run. |
| `/.well-known/oauth-protected-resource/mcp/{org}` | Tells a program where to ask for access. | The same: programs read it by themselves. |
| `/.well-known/oauth-authorization-server/oauth/{org}` | Tells a program how to ask for access. | The same: programs read it by themselves. |
| `/proofs/{organization}/.well-known/openid-configuration` | Tells another service how to check who a step of a workflow is. | The same: such services read it by themselves. workflows_proofs says what to enter there. |
| `/proofs/{organization}/keys` | The public keys with which another service checks who a step of a workflow is. | The same: such services read it by themselves. |
| `/oauth/{org}/authorize` | Takes a person to the page where they decide about a program. | programs_review and programs_approve do what that page does. |
| `/oauth/{org}/token` | Gives a connected program its next access token. | The same: programs use it by themselves. |
| `/oauth/{org}/register` | Registers a program that has no page about itself. | The same: programs use it by themselves. |
| `/oauth/{org}/revoke` | Lets a program give up its access. | The same, or programs_remove. |
| `/git/{org}/{repo}/info/refs` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
| `/git/{org}/{repo}/git-upload-pack` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
| `/git/{org}/{repo}/git-receive-pack` | Git over HTTPS, for git clone, fetch and push. | This same address, with the agent's access token as the password. |
| `/auth/start` | Says whether anyone uses this Plumbline yet, and how it sends mail. | Only decides which first screen a person sees. An agent has an organization and an access token before it connects. |
| `/auth/email` | Sends a code to an email address. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/email/check` | Takes the code from an email. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/email/add` | Adds a proven address to an account. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/passkey` | Asks a passkey to prove who is there. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/passkey/add` | Adds a passkey. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/passkey/check` | Signs in with a passkey. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/password` | Takes a password. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/password/code` | Takes a code from an authenticator app. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/password/new` | Starts setting a password. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/password/set` | Sets a password. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/recover` | Gets an account back. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/sign-out` | Signs a device out. | account_sign_out ends any of a person's devices. An agent is not signed in between requests. |
| `/auth/sso/back` | Signs a person in through their organization's identity provider. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/sso/finish` | Signs a person in through their organization's identity provider. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/sso/{org}` | Signs a person in through their organization's identity provider. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/auth/sso/{org}/metadata` | What an identity provider needs to know about Plumbline. | The same address, which anyone can read. |
| `/auth/sso/{org}/secret` | Keeps the secret that an identity provider gave for Plumbline. | Left to an administrator: it is a secret of the organization that must not pass through an agent. |
| `/scim/{org}/ServiceProviderConfig` | An identity provider keeps the members of an organization current. | This same address with an access token, or the operations of access, such as access_members. |
| `/scim/{org}/ResourceTypes` | An identity provider keeps the members of an organization current. | This same address with an access token, or the operations of access, such as access_members. |
| `/scim/{org}/Users` | An identity provider keeps the members of an organization current. | This same address with an access token, or the operations of access, such as access_members. |
| `/scim/{org}/Users/{id}` | An identity provider keeps the members of an organization current. | This same address with an access token, or the operations of access, such as access_members. |
| `/scim/{org}/Groups` | An identity provider keeps the groups that teams follow current. | This same address with an access token, or the operations of access, such as access_groups. |
| `/scim/{org}/Groups/{id}` | An identity provider keeps the groups that teams follow current. | This same address with an access token, or the operations of access, such as access_groups. |
| `/machines/{org}/line` | A machine holds a line open for the next visitor of the preview or terminal that it runs. | Only a machine that holds the step can use it, with its own key. An agent visits what it runs. |
| `/enter/{org}/{door}` | Sends someone who may see a preview on to the preview's own address. | This same address with the agent's access token. It leads to the preview and gives a cookie for it. |
| `/terminal/{org}/{door}` | A terminal where a step failed, as a WebSocket. | This same address with the agent's access token. What is typed goes in binary messages, and what is shown comes back in them. |
| `/editor/{org}/{door}` | SSH to a workbench for whoever opened it, as a WebSocket. An editor uses it through the command line program. | This same address with the agent's access token, or `plumbline connect` for a program that speaks SSH. |
| `/lines/{org}/{door}` | A server of this Plumbline asks another for a line that a machine holds to it. | Only the servers use it among themselves, each with a pass that they seal. An agent uses the two addresses above. |
