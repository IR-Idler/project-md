# Project MD 1.0 launch plan

Goal: Project MD goes on sale on the App Store for **$0.99**, iPhone, iPad and
Mac **on the same day**, as one purchase (Universal Purchase). The app's code
becomes private; a separate public repo holds the website.

Who does what: **Claude** = can do it in a session; **Erik** = needs your
Apple account, your Mac's keychain or a click in App Store Connect.

The text to paste is in [1.0 listing.md](1.0%20listing.md).

---

## Part 1: Get everything ready (no rush, nothing is public yet)

### 1. Website in its own public repo: DONE (2026-12-13)
Same setup as Think Again (`think-again-website`).
- Create the public repo `IR-Idler/project-md-website` and move the contents of
  `docs/` into it (folder `Project MD/website/`, ignored by the app's repo).
- Turn on GitHub Pages → https://ir-idler.github.io/project-md-website/
- Change the home page for the paid launch: no "Free", no donate box, no GitHub
  links, no .dmg download. The buttons say "Coming soon to the App Store" until
  launch day.
- The privacy and support pages are already written (`docs/privacy.html`,
  `docs/support.html`). The App Store needs these URLs to work **before** you submit.

### 2. Screenshots (Claude)
iPhone from the Simulator, iPad from the Simulator, Mac from the app. Sizes and
suggested shots are at the end of the listing file. Saved to `App Store/screenshots/`.

### 3. Mac App Store one-time setup (Erik, about 20 minutes)
This is the step most likely to hit a snag, because the Mac build has never been
uploaded. Do it early. Steps are in `README.md` under "Mac App Store":
certificates, the iCloud identifier, the provisioning profile.

### 4. Upload both builds (Erik, Claude can guide)
Both are version **1.0.0**.
- **iPhone/iPad:** Xcode → Product → Archive → Distribute → App Store Connect.
- **Mac:** `scripts/build-mac-app-store.sh 1`, then drag the `.pkg` into Transporter.
- Wait for both builds to show up in App Store Connect (10–30 min each).
- Test the Mac build through TestFlight on your Mac once before submitting.

### 5. Fill in App Store Connect (Erik, paste from the listing file)
- **Add the macOS platform** to the existing Project MD app (the "+" next to iOS).
  That's what makes it one purchase.
- App Information (shared by both): name, subtitle, category, privacy policy URL,
  age rating, App Privacy → "Data Not Collected".
- Pricing and Availability: **$0.99**, all countries. Turn **off** "iPhone and
  iPad Apps on Apple Silicon Macs".
- **iOS version 1.0.0**: description, keywords, promo text, support URL,
  screenshots (iPhone + iPad), pick the build, review notes.
- **macOS version 1.0.0**: the same text again (each platform has its own copy),
  Mac screenshots, pick the Mac build, review notes.

### 6. Submit both, with manual release (Erik)
On **both** versions, under "Version Release" choose
**"Manually release this version"**. Then submit both for review.

This is how both go live on the same day: Apple reviews them separately (often
1–2 days, sometimes different days), and each waits at **"Pending Developer
Release"** until you press the button. If one gets rejected, fix it and submit
again. The approved one just waits.

---

## Part 2: Launch day (when both say "Pending Developer Release")

### 7. Release (Erik, 1 minute)
In App Store Connect press **Release This Version** on the iOS version, then on
the macOS version. It can take a few hours until the app shows up in search
everywhere; the direct link works sooner.

### 8. Website goes live with App Store links (Claude)
The link is `https://apps.apple.com/app/id<Apple ID>`. The Apple ID is the number
in App Store Connect → App Information. Swap the "Coming soon" buttons for real ones.

### 9. Goodbye to the GitHub download (Claude, with your OK)
- People who have the free GitHub Mac app keep it. It keeps working, it just
  won't get updates.
- Publish one last GitHub release whose text says "Project MD is now on the App
  Store" with the link. The old app's daily update check shows it to them as an
  update notice.
- **About a week later:** make `IR-Idler/project-md` private (GitHub → Settings →
  Danger Zone → Change visibility). Waiting a week gives the old Mac apps time to
  see the notice; after that the check just stops quietly.

### 10. Tidy up (Claude)
- Remove `docs/` from the app's repo (the website lives in its own repo now).
- Update `overview.md`, `README.md` and `CLAUDE.md`: live on the App Store, the
  GitHub download is retired, the website repo is separate.
- Optional later: delete the GitHub update check and the `.dmg` release workflow,
  since every build is an App Store build from now on.

---

## Already done
- Small Business Program (15% fee): enrolled.
- App record, bundle ID, TestFlight: exist.
- `ITSAppUsesNonExemptEncryption = false` is set for iOS and Mac, so no export
  questions on each upload.
- Settings page in the app: text no longer says "free" or "more systems on the
  way"; the website link points to the new website address.
- Privacy and support pages written.
- Website moved to the public repo `project-md-website` and live; home page no
  longer says "free", shows "App Store, coming soon".
- Listing text written.
