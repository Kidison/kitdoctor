# How KitDoctor handles data

**The app works offline.** There is no KitDoctor account, analytics SDK, automatic crash upload or automatic update check. You can try the built-in demo without connecting hardware.

- **MIDI.** KitDoctor lists the ports your operating system exposes and listens to the input you connect. If you choose a MIDI thru output, the app forwards messages to that port. Other software, hardware or a network MIDI service may receive them depending on your routing.
- **Recordings and charts.** Analysis runs on your computer. A take stays in memory until you save it. Saved JSON includes the entire take, including hits outside an edited song range. KitDoctor reads the chart you choose.
- **Preferences.** Settings and note bindings are stored locally. The [player guide](QUICKSTART.md#files-and-preferences) lists the folders for each platform.
- **Sharing.** Copying a report places it on your system clipboard. Saved reports, CSV files and recordings can include MIDI device names, labels, timing and velocity data. Check the contents and any screenshots before posting. Clipboard and file sync depend on your system settings.
- **Website.** GitLab Pages serves the downloads. The page uses your browser’s platform information locally to highlight a download. KitDoctor adds no download counter, analytics service or tracking pixel. GitLab handles web requests under its own [privacy statement](https://about.gitlab.com/privacy/).

To inspect these behaviors, start with [MIDI input and forwarding](src/midi_in.rs), [session handling](src/app.rs), [reports](src/report.rs) and [the website](pages/index.html).
