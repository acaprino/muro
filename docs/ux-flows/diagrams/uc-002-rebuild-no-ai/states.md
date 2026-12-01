# UC-002 State Diagram — Re-export / Rebuild Lifecycle

```mermaid
stateDiagram-v2
    [*] --> ViewingProject
    ViewingProject --> ExporterOutdated: Built With Older Muro
    ViewingProject --> ExporterCurrent: Built With Current Muro

    ExporterOutdated --> ConfirmRebuild: Click Re-export (No AI)
    ExporterCurrent --> ConfirmRebuild: Click Re-export (No AI)

    ConfirmRebuild --> ViewingProject: Cancel
    ConfirmRebuild --> Rebuilding: Confirm Re-export
    Rebuilding --> RebuildDone: Patch Version Saved
    Rebuilding --> StaleDigest: File Changed on Disk
    Rebuilding --> RebuildError: Build Failed

    StaleDigest --> ViewingProject: Click Reload Project
    RebuildError --> ViewingProject: Dismiss / Retry
    RebuildDone --> SyncHandoff: Click Sync to Harnesses
    RebuildDone --> ExportingFolder: Click Export to Folder
    RebuildDone --> ExporterCurrent: Return to Workspace
```
