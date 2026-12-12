---
name: Project MD
tagline: Lightweight Kanban board where every board is a plain Markdown file
status: 1.0 release candidate
platform: macOS, iOS (TestFlight beta)
logo: src-tauri/icons/icon.png
website: https://ir-idler.github.io/project-md/
github: https://github.com/IR-Idler/project-md
socials:
colors:
  Background (paper): "#F4F4F3"
  Ink: "#26272B"
  Green (accent): "#30A46C"
  Muted: "#7D7D79"
fonts:
  Wordmark: system monospace (SF Mono), 700
  Text: system sans (SF Pro)
---

## What it does
A Kanban board for one-person teams. Lists are `##` headings, cards are `###` headings, so boards work in any editor and on any device. Built with Tauri.

## Current state
- macOS download available on GitHub Releases (signed and notarized)
- iPhone and iPad: TestFlight beta (https://testflight.apple.com/join/BHt86z9U)
- Version 1.0.0 prepared for the App Store (iPhone, iPad, Mac) and the GitHub Mac download
- Board folders (pick a folder once, like an Obsidian vault; iCloud syncs iPhone and Mac)
- Windows and Android: dropped for now (2026-12-13)
- Launch plan: App Store only, $0.99, one purchase for iPhone, iPad and Mac, released on the same day (see `App Store/launch plan.md`)
- Website moved to its own public repo: https://ir-idler.github.io/project-md-website/ (no "free" anymore, App Store "coming soon")

## Design language
Light, paper-like neutrals with small colored card markers (🟥 🟧 🟨 🟩 🟦 🟪). The marker colors belong to the app's cards, not the brand: the brand is ink, paper and the green from the logo.
