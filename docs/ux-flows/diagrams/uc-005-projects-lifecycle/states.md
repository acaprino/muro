# UC-005 State Diagram — Workspace, Prompt Simulator & Overlay Inspector

```mermaid
stateDiagram-v2
    [*] --> ProjectsList

    state ProjectsList {
        [*] --> Loaded
        Loaded --> ConfirmingRowRebuild: Click Rebuild (no AI)
        ConfirmingRowRebuild --> Loaded: Cancel or Started
    }

    ProjectsList --> WorkspaceOpen: Click Project Name

    state WorkspaceOpen {
        [*] --> GraphIdle
        GraphIdle --> SimulatingPrompt: Enter in PromptSimulatorBar
        SimulatingPrompt --> GraphLit: Decision Valid (Steps Numbered)
        SimulatingPrompt --> GraphIdle: Cancel Prompt Test or Tab Switch
        GraphLit --> GraphIdle: Clear Prompt Test
        GraphIdle --> OverlayInspectorOpen: Select Node / Example / Input
        GraphLit --> OverlayInspectorOpen: Select Step Chip or Node
        OverlayInspectorOpen --> GraphIdle: Close or Escape
    }

    WorkspaceOpen --> ProjectsList: Click All Projects
    WorkspaceOpen --> SyncTransition: Click Install via Sync
```
