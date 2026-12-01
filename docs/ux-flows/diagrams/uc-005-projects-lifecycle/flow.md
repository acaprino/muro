# UC-005 Flowchart — Projects, Prompt Simulator & Settings Lifecycle

```mermaid
graph TD
    Start((Projects / Settings)) --> Projects[Projects List]
    Projects --> ListAct{List Action?}
    ListAct -->|New / Open .mp| AddProj([Create or Pick .mp])
    AddProj --> Projects
    ListAct -->|Row Rebuild no AI| Rebuild[[UC-002 Shared RebuildDialog]]
    ListAct -->|Click Project Name| Workspace[Project Workspace]

    Workspace --> Intent{User Intent?}
    Intent -->|PromptSimulatorBar Enter| Sim([Live simulate -> Number Graph Steps])
    Intent -->|Click Node / Example / Input| ProjInsp[Project Inspector Overlay]
    Intent -->|Banner or Bar Rebuild no AI| Rebuild
    Intent -->|Add Input / Harmonize / Move Pin| AiEdit([AI Run -> Activity Log])
    Intent -->|More: Export / Release| Meta([Export Folder or Release to Git])
    Intent -->|Install via Sync| Sync[[UC-001 Sync Screen]]

    Sim --> Workspace
    ProjInsp -->|Close / Escape| Workspace
    Meta --> Workspace

    Settings[Settings Screen] --> SetAct{Settings Area?}
    SetAct -->|Realtime Sync| AutoToggles([Continuous Scan + 3 Auto-Apply Toggles])
    SetAct -->|AI Engine| DynAgent([Coding Agent from Configured Harnesses + Models])
    AutoToggles --> Sync
    DynAgent --> Sim

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef decision fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    classDef action fill:#d4edda,stroke:#28a745,stroke-width:1px
    class Projects,Workspace,ProjInsp,Settings screen
    class ListAct,Intent,SetAct decision
    class AddProj,Sim,AiEdit,Meta,AutoToggles,DynAgent action
```
