# UC-003 State Diagram — Checking & Updating Project Inputs

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> CheckingUpstreams: Click Check All Inputs
    CheckingUpstreams --> UpToDate: 0 Behind
    CheckingUpstreams --> UpdatesAvailable: >=1 Behind or Drifted
    CheckingUpstreams --> CheckFailed: Network or Git Error

    CheckFailed --> CheckingUpstreams: Retry
    UpdatesAvailable --> ConfiguringUpdate: Click Update N Inputs
    ConfiguringUpdate --> UpdatesAvailable: Cancel
    ConfiguringUpdate --> RunningUpdate: Confirm Update

    state RunningUpdate {
        [*] --> ComparingFiles
        ComparingFiles --> LocalPinMove: No Source Diff (Free)
        ComparingFiles --> AiHarmonizing: Source Changed (Claude Code)
        LocalPinMove --> SavingArchive
        AiHarmonizing --> SavingArchive
    }

    RunningUpdate --> CompletedHandoff: Saved New .mp
    RunningUpdate --> RunFailed: Error or Cancelled
    RunFailed --> Idle: Inspect Log in Activity
    CompletedHandoff --> Idle: Done or Sync
```
