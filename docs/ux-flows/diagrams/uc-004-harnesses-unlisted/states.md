# UC-004 State Diagram — Always-Overlay Harness Inspector & Unlisted Policy

```mermaid
stateDiagram-v2
    [*] --> SyncView

    SyncView --> OverlayInspectorOpen: Click Outline Harness Header
    SyncView --> UnlistedPolicyEdit: Select 3-Way Unlisted Radio

    state OverlayInspectorOpen {
        [*] --> ViewingHarness
        ViewingHarness --> DirtyForm: Edit Name / Root / Pause / Exclusive
        DirtyForm --> ConfirmDiscard: Escape or Click Another Harness
        ConfirmDiscard --> DirtyForm: Keep Editing
        DirtyForm --> SavingHarness: Click Save
        SavingHarness --> ViewingHarness: Saved
        SavingHarness --> SaveError: Refused
        SaveError --> DirtyForm: Fix
        ViewingHarness --> ConfirmStop: Click Stop Managing
        ConfirmStop --> ViewingHarness: Cancel
    }

    OverlayInspectorOpen --> SyncView: Close / Discard / Removed

    state UnlistedPolicyEdit {
        [*] --> SavingTargets
        SavingTargets --> SavingAutoRemove: Update auto_remove_unlisted & auto_sync
        SavingAutoRemove --> RealtimeRemovalActive: Immediate Chosen
        SavingAutoRemove --> ConfirmOrLeaveActive: Leave or Ask Chosen
    }

    UnlistedPolicyEdit --> SyncView: Policy Synchronized with Settings
```
