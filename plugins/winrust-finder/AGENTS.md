# winrust-finder

A dedicated Finder-style file manager application for WinRust. It starts as a separate application and owns its window identity and saved navigation state. It reuses the existing Explorer icon resources and the shared file picker crate; the UI and application state live in this plugin.

The initial implementation is bootstrapped from the mature Rust Explorer file-management implementation. Keep Finder-specific presentation and behavior here rather than adding macOS-only presentation branches to rust-explorer. Shared file operations should be extracted into a common crate before the two applications diverge substantially.
