# UC-003 Flowchart — Check & Update Project Inputs

```mermaid
graph TD
    Start((Open Workspace)) --> Workspace[Project Workspace]
    Workspace --> CheckBtn([Click Check Inputs for Updates])
    CheckBtn --> Fetch([Query All Upstream Pins])
    Fetch --> Status{Any Behind or Drifted?}
    Status -->|All Current| AllOk>Inline Note: All Inputs Up to Date]
    AllOk --> Workspace
    Status -->|Updates Found| InlineBadges[Inputs Show Version Pills]
    InlineBadges --> OpenUpdate([Click Update N Inputs])
    OpenUpdate --> Dialog[Update Inputs Dialog]
    Dialog --> Mode{Files Changed Upstream?}
    Mode -->|Identical Files| FreeMove([Move Pin Locally - Free])
    Mode -->|Changed Files| AiRun([Claude Code Re-harmonize])
    FreeMove --> Done[Rebuild Complete Handoff]
    AiRun --> AiResult{AI Run Result?}
    AiResult -->|Success| Done
    AiResult -->|Failed or Cancelled| Err([Show Error + Log in Activity])
    Err --> Workspace
    Done -->|Sync Now| SyncReview[[UC-001 Review & Apply]]

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef decision fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    classDef action fill:#d4edda,stroke:#28a745,stroke-width:1px
    classDef error fill:#f8d7da,stroke:#dc3545,stroke-width:1px
    class Workspace,InlineBadges,Dialog,Done screen
    class Status,Mode,AiResult decision
    class CheckBtn,Fetch,OpenUpdate,FreeMove,AiRun,AllOk action
    class Err error
```
