# UC-002 Flowchart — Re-export / Rebuild with Current Muro (No AI)

```mermaid
graph TD
    Start((Entry)) --> EntryFrom{Where From?}
    EntryFrom -->|Projects List Row CTA| Projects[Projects List]
    EntryFrom -->|Open Project| Workspace[Project Workspace]
    Projects -->|Click Rebuild no AI| Confirm[Shared RebuildDialog]
    Projects -->|Open Project| Workspace
    Workspace --> UpgradeCheck{exporterUpgrade?}
    UpgradeCheck -->|Unbuilt export_harnesses empty| NeedsHarm([Disabled: Use Harmonize again])
    UpgradeCheck -->|Older Muro or Missing Harness| ShowBanner([Banner + Rebuild no AI CTA])
    UpgradeCheck -->|Up to Date| ActionBar([Action Bar: Rebuild no AI…])
    ShowBanner --> Confirm
    ActionBar --> Confirm
    Confirm -->|Cancel| Workspace
    Confirm -->|Confirm Rebuild no AI| RunRebuild([rebuild_project: Zero AI, Stamp muro_version])
    RunRebuild --> Result{Success?}
    Result -->|Yes| Done[Updated .mp + Patch Bump]
    Result -->|Digest Mismatch / Busy| Err([Error Notice])
    Err --> Workspace
    Done -->|Continuous Scan ON| AutoSync([Watcher Syncs Within 4s])
    Done -->|Manual Sync| Sync[[UC-001 Sync Screen]]
    Done -->|Export Folder| ExportFolder[More -> Export to Folder]

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef decision fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    classDef action fill:#d4edda,stroke:#28a745,stroke-width:1px
    classDef error fill:#f8d7da,stroke:#dc3545,stroke-width:1px
    class Projects,Workspace,Confirm,Done,ExportFolder screen
    class EntryFrom,UpgradeCheck,Result decision
    class ShowBanner,ActionBar,RunRebuild,AutoSync action
    class NeedsHarm,Err error
```
