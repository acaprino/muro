# Master Screen Map — Muro Desktop (PR #59)

Navigation architecture across all shipped screens inside the suite window shell (`Sync`, `Projects`, `Activity`, `Settings`) and `@acaprino/sigrid` regions, including always-overlay right inspectors (`OverlayInspector`) and continuous background watcher integration.

```mermaid
graph TD
    subgraph Shell["Top-Level Views (Tab Bar)"]
        Sync[Sync Screen]
        Projects[Projects List]
        Activity[Activity Log]
        Settings[Settings]
    end

    subgraph SyncFlows["Sync, Watcher & Harness Flows"]
        Watcher([Background Watcher 4s])
        SyncReview[Review & Apply Sheet]
        PluginDetail[Plugin Detail Drawer]
        HarnessInsp[Harness Inspector Overlay]
        Unlisted[Unlisted Section 3-Way Rule]
    end

    subgraph ProjectFlows["Project, Rebuild & Simulator Flows"]
        Workspace[Project Workspace]
        PromptBar[PromptSimulatorBar Above Graph]
        ProjectInsp[Project Inspector Overlay]
        Rebuild[RebuildDialog No-AI]
        InputsUpdate[Move Pin / AI Edit Dialogs]
        ExportFolder[Export to Folder / Release]
    end

    Watcher -->|Auto-Apply Enabled Categories| Sync
    Watcher -->|Log Outcome| Activity
    Settings -->|3 Auto-Apply Toggles & Dynamic AI Agent| Watcher
    Settings <-->|Sync 3-Way Unlisted Rule| Unlisted

    Sync -->|Check Now / Row Refresh| Sync
    Sync -->|Apply / Review| SyncReview
    SyncReview -->|Confirm| Sync
    Sync -->|Click Plugin Row| PluginDetail
    Sync -->|Click Outline Harness Header| HarnessInsp
    Sync -->|Scroll to Unlisted| Unlisted
    Unlisted -->|Add to List| Sync
    HarnessInsp -->|Sync This Harness| SyncReview

    Projects -->|Direct Rebuild No-AI| Rebuild
    Projects -->|Open Project| Workspace
    Workspace -->|Test Prompt Enter| PromptBar
    PromptBar -->|Light & Number Steps| Workspace
    Workspace -->|Select Node / Example / Input| ProjectInsp
    Workspace -->|Banner or Bar Rebuild No-AI| Rebuild
    Rebuild -->|Patch Bump .mp| Watcher
    Workspace -->|Add Input / Harmonize / Move Pin| InputsUpdate
    Workspace -->|More: Export / Release| ExportFolder
    Workspace -->|Install via Sync| Sync

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef modal fill:#d4edda,stroke:#28a745,stroke-width:1px
    classDef auto fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    class Sync,Projects,Activity,Settings,Unlisted,Workspace,PromptBar screen
    class SyncReview,PluginDetail,HarnessInsp,ProjectInsp,Rebuild,InputsUpdate,ExportFolder modal
    class Watcher auto
```
