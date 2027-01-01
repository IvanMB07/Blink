# Todoist Desktop — Project Specification

- **Document status:** Draft 0.1
- **Project status:** Requirements and technical discovery
- **Target platform:** Windows 10 and Windows 11
- **Implementation language:** Rust
- **Data provider:** Todoist API

## 1. Product overview

Todoist Desktop is a lightweight Windows desktop companion for Todoist. Its primary purpose is to let the user understand their workload at a glance—especially today's tasks and the next few days—and perform a limited set of common task-management actions.

The application is not intended to reproduce the complete Todoist product. Todoist remains the authoritative source of task data; Todoist Desktop provides an alternative desktop interface focused on visibility, quick access and minimal editing.

## 2. Product principles

1. **At-a-glance first.** The current plan should be understandable immediately after opening the application.
2. **Minimal interface.** Avoid unnecessary decoration, visual noise and controls.
3. **Desktop-native character.** The application should feel at home on Windows rather than like a web page wrapped in a desktop window.
4. **Todoist remains authoritative.** Local data may be cached, but successful changes must be reflected in Todoist.
5. **Small, deliberate feature set.** Do not expand into a full task manager unless a real use case justifies it.
6. **Consistent experience.** Full and compact windows must use the same application state and task data.

## 3. Target user and primary use cases

The initial target is a single user connecting their own Todoist account.

Primary use cases:

- Open the application and see today's outstanding tasks.
- Review tasks scheduled for upcoming days.
- Check the day's tasks in chronological order.
- Browse tasks in a calendar.
- Open a task's details and make a small edit.
- Complete or reopen a task.
- Create a task or move it to another date.
- Keep a compact task view available while using other desktop applications.

Team collaboration, multi-account workflows and advanced productivity analytics are outside the initial scope.

## 4. Product experience and navigation

### 4.1 Main window

The full application window is the primary workspace. The proposed structure is:

- **Navigation sidebar:** planning views and the user's Todoist projects.
- **Main content area:** content for the selected view.
- **Task detail panel:** appears when a task is selected; supports inspection and editing.
- **Status area:** synchronization state and last successful update, where useful.

The exact layout, window dimensions and responsive behaviour remain design decisions.

### 4.2 Compact window

The application must also support a compact window intended for quick consultation while other applications are in use.

The compact window should reuse the same data and application logic as the main window. It should not be a separate application or maintain independent task state.

The exact contents and controls of compact mode remain to be specified. The minimum expected use is quick consultation of today's tasks; completing a task is a candidate interaction.

### 4.3 Visual direction

The visual reference is the design language and general philosophy of JustNotes:

- Minimal, clean and restrained.
- Clear typography and information hierarchy.
- Consistent spacing and alignment.
- Subtle separators rather than excessive borders or cards.
- Limited use of colour, primarily for meaningful task states and priorities.
- Native-feeling Windows controls and window behaviour.

The supplied Todoist Desktop mock-up is a layout reference, not a requirement to reproduce Todoist's branding or exact interface. The UI should be designed specifically for this project.

### 4.4 Task detail and editing

Selecting a task should expose its details in a side panel. The panel should keep the main task list visible and avoid opening a separate dialog for every ordinary edit.

The initial editing scope is limited to the fields required by the agreed product scope: title, description, due date/time and priority. The final field set must be checked against the Todoist API before implementation.

## 5. Functional requirements

The priorities below describe the proposed delivery order, not a claim that every feature is already technically validated.

### 5.1 Planning and task visibility

| ID | Requirement | Priority |
|---|---|---|
| FR-001 | Provide a Today view showing outstanding tasks for the current day, including available time and priority information. | Core |
| FR-002 | Provide an Upcoming view grouping future tasks by date. | Core |
| FR-003 | Provide a daily agenda ordered chronologically, distinguishing tasks without a specified time. | Core |
| FR-004 | Provide a calendar view. Monthly and weekly presentation are still to be decided. | Core |
| FR-005 | Display overdue outstanding tasks clearly without misrepresenting them as tasks scheduled for today. | Core |
| FR-006 | Allow navigation to the user's Todoist projects. | Core |

### 5.2 Task operations

| ID | Requirement | Priority |
|---|---|---|
| FR-010 | Complete a task. | Core |
| FR-011 | Reopen a completed task, where supported by the API. | Core |
| FR-012 | Create a task. | Core |
| FR-013 | Edit a task's title, description, due date/time and priority, subject to API support. | Core |
| FR-014 | Reschedule a task by changing its due date/time. | Core |
| FR-015 | Delete a task, with an explicit confirmation step. | Later / proposed |
| FR-016 | Display task details in a side panel. | Core |

### 5.3 Organisation and navigation

| ID | Requirement | Priority |
|---|---|---|
| FR-020 | Provide a navigation sidebar for planning views and projects. | Core |
| FR-021 | Sort tasks by date and priority initially. | Core |
| FR-022 | Support additional sorting options such as name and project. | Later |
| FR-023 | Group tasks by date initially, with project, priority and label grouping as possible extensions. | Later |
| FR-024 | Support multi-select task operations. | Later |
| FR-025 | Support drag-and-drop task rescheduling or movement between appropriate dates/sections. | Later |

### 5.4 Windows integration

| ID | Requirement | Priority |
|---|---|---|
| FR-030 | Provide both a full window and a compact window. | Core |
| FR-031 | Provide access through the Windows system tray. | Core |
| FR-032 | Support optional launch at Windows startup. | Core |
| FR-033 | Allow manual refresh and automatic refresh. | Core |
| FR-034 | Show synchronization status and the last successful update. | Core |

## 6. Non-functional requirements

### 6.1 Performance and resource use

- The application should remain lightweight and responsive during ordinary use.
- The UI should not block while network requests are in progress.
- Refresh operations should avoid unnecessary API requests.
- Resource use must be measured on representative builds; no RAM or disk-size target has yet been established.

### 6.2 Reliability and data consistency

- Todoist is the source of truth.
- The application may keep a local cache for faster rendering and temporary offline viewing.
- A cached view must be identifiable as potentially stale when synchronization has failed.
- Failed writes must be reported; the UI must not imply that a change succeeded before the API confirms it.
- Concurrent changes made in Todoist or another client must be reconciled on refresh.
- Destructive operations must have clear confirmation and error handling.

### 6.3 Security and privacy

- The Todoist access token must not be stored in source code, logs or plaintext configuration files.
- Secure local credential storage on Windows must be evaluated during technical design.
- Network communication with Todoist must use HTTPS.
- Logs should avoid task content and credentials unless there is a specific, justified diagnostic need.
- The application should request only the access needed for its intended functionality.

### 6.4 Accessibility and usability

- Support keyboard navigation for common actions.
- Use clear focus indicators and meaningful control labels.
- Do not rely on colour alone to communicate priority or task state.
- Respect Windows text scaling and display scaling where supported by the selected UI framework.

## 7. Data and synchronization model

Todoist is the authoritative task store. Todoist Desktop is a client.

The proposed synchronization behaviour is:

1. Load the most recent local cache, if one exists.
2. Retrieve current data from the Todoist API.
3. Update the UI as fresh data becomes available.
4. Allow the user to request a manual refresh.
5. Refresh periodically while the application is running.
6. Apply task changes through the API and reflect them as successful only after confirmation.

The automatic refresh interval has not yet been selected. The application must respect API limits and handle rate limiting, connectivity failures and authentication errors.

A local cache is optional at the implementation level; its storage technology and invalidation strategy remain open design decisions.

## 8. Proposed delivery phases

### Phase 0 — Discovery and specification

- Confirm supported Todoist API operations and data models.
- Select the Rust UI framework.
- Define full-window and compact-window behaviour.
- Define credential storage and synchronization strategy.
- Turn this draft into an implementation-ready specification.

### Phase 1 — Core client

- Connect a Todoist account securely.
- Retrieve and display tasks.
- Implement Today and Upcoming views.
- Implement task completion and basic task details.
- Implement basic creation, editing and rescheduling.
- Add refresh and synchronization status.

### Phase 2 — Desktop experience

- Add daily agenda and calendar.
- Add project navigation and the complete detail panel.
- Add compact-window mode.
- Add system-tray integration and startup preference.
- Refine visual design and keyboard behaviour.

### Phase 3 — Extended interactions

- Add deletion if not already included in the core release.
- Add further sorting and grouping.
- Evaluate multi-select and drag-and-drop.
- Consider additional desktop conveniences based on actual use.

The phases are a proposed order and may be adjusted after API and framework validation.

## 9. Technical direction and open decisions

| Topic | Current direction | Status |
|---|---|---|
| Language | Rust | Selected |
| Platform | Windows 10/11 | Selected |
| Task provider | Todoist API | Selected; endpoint capabilities to verify |
| UI framework | Slint, egui or native Windows UI are candidates | Open |
| Local persistence | Optional cache | Open |
| Credential storage | Windows secure credential storage | To validate |
| Compact window | Shared application state with the main window | Direction selected; behaviour open |
| Auto-refresh interval | Periodic refresh | Open |
| Calendar modes | Monthly and/or weekly | Open |
| Startup behaviour | User-configurable | Direction selected |
| Licensing | Not selected | Open |

No UI framework or API endpoint should be treated as final until it has been checked against the requirements and current official documentation.

## 10. Out of scope for the initial product

Unless later justified, the initial product will not attempt to implement:

- A complete replacement for Todoist.
- Team administration and collaboration workflows.
- Multiple Todoist accounts.
- Full parity with all Todoist filters and advanced search.
- Comments, attachments and activity feeds.
- Karma, productivity analytics and gamification.
- A separate task database that competes with Todoist as the source of truth.
- Mobile clients or cross-platform support.

## 11. Acceptance criteria for the first usable release

The first usable release should meet these observable conditions:

- The user can authenticate with their Todoist account without embedding credentials in the application.
- The Today and Upcoming views display data retrieved from the connected account.
- Task completion and the agreed basic task operations are reflected in Todoist.
- Network failures and rejected changes are visible to the user.
- The application can refresh data manually and automatically.
- The main interface remains responsive while synchronization is in progress.
- The application provides a clear path to inspect and edit a task.
- No local-only task change is presented as successfully synchronized.

## 12. Project independence

Todoist Desktop is an independent, unofficial project. It is not developed, affiliated with, endorsed by or maintained by Doist. Todoist and related product names are trademarks of their respective owners.
