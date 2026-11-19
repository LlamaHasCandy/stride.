# Stride 0.6.1

Profile cards and startup selection, browser imports for Chrome/Edge/Brave/Vivaldi/Opera/GX/Firefox, manual exports from unlisted browsers, Rust-only password CSV import into the existing encrypted vault, and direct region selection with configurable Stride Lens providers.

Extract the full matching x64 or ARM64 release package and run Stride.exe. WebView2 Evergreen Runtime is required. Storage stays under LocalAppData/Stride; existing profiles and prior releases are preserved.

Google Lens is the default visual search provider. Setup and Settings > Stride Lens also offer Bing, ChatGPT, Claude, Grok and Gemini. The selected image is sent on drag release unless Review before sending is enabled. AI providers may require sign-in. Adapters have synthetic tests; live upload compatibility is not manually verified. Google decides whether results include an AI Overview.

Read IMPLEMENTATION.md, VALIDATION.md and SECURITY-AUDIT.md for exact scope, test evidence, native-runtime blockers and unfinished features. No personal profile reset is required.