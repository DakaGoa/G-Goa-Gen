# Goa-Gen AI MIDI 2.4.1

Free and open source Goa trance MIDI generator for Windows x64. It writes four-bar loops with Gemini, Codex and Claude, plays them, and lets you drag each sound into your DAW. VST3 and CLAP instrument with stereo audio and one MIDI output.

![Goa-Gen in its default skin, Original](docs/skin-original.png)

*Original, the default skin. Pick another under Settings.*

| Silver Box | Porcelain |
| --- | --- |
| ![Silver Box skin](docs/skin-silver-box.png) | ![Porcelain skin](docs/skin-porcelain.png) |
| **Graphite** | **Emerald** |
| ![Graphite skin](docs/skin-graphite.png) | ![Emerald skin](docs/skin-emerald.png) |

Website: https://dakagoa.com/goagen/

## Install

1. Download the zip from the [latest release](https://github.com/DakaGoa/G-Goa-Gen/releases/latest) and unpack it.
2. Close your DAW and copy `Goa-Gen AI MIDI.vst3` to `C:\Program Files\Common Files\VST3`, or the `.clap` file to `C:\Program Files\Common Files\CLAP`.
3. Rescan plugins in your DAW.

Needs 64-bit Windows and nothing else. The files are not signed, so Windows may warn about them. It has the same plugin ID as 1.x, so it replaces that version and opens its projects.

## Use

- **Preview** plays the loop while the DAW is stopped. **Host sync** follows the DAW. **M** mutes, **S** solos, and clicking a note plays it.
- **Drag** beside a track drops only that sound into the DAW, for example just Arp or just Bass. The drag button at the top drops the full loop. **Export** saves a file.
- **In FL Studio:** drop a single sound on a channel in the Channel rack. Drop the full loop on the empty workspace, answer the save question, then untick **Start new project** in the import window. You get one named channel per sound. The Playlist does not take MIDI files.
- **Settings** at the top has the skins, tips, contact links and the version. **Check for updates** asks GitHub (`DakaGoa/G-Goa-Gen` releases, tags like `v2.2.0`) only when you click it, and never installs anything. Skins: **Original**, **Silver Box**, **Porcelain**, **Graphite** and **Emerald**. All have the same controls, though a few look different: tracks switch on with a light, a slider switch or a tick, and Root key is a knob in Silver Box. In Graphite, click a track to see it in the piano roll. The skin is remembered for every project.
- The size menu at the top goes from 75% to 300%, as far as your screen allows. **Auto** picks a size for the screen.
- Hover over a control for a short explanation.

## How the AI works

Goa-Gen does not train AI on recordings or artists, and has no songs or samples inside. Every loop is written live, from your text and settings. It is not perfect, but it is enough as a starting point to give you some ideas.

The AI models themselves are made by Google, OpenAI and Anthropic, who decide what those are trained on.

## AI providers

**Claude and Codex without a key:** if Claude Code or the Codex command-line app is installed and signed in on this computer, the plugin connects through it. Open **API settings** and pick the provider's tab to see the connection, or to switch between the app and an API key. Requests count towards the limits of the account you are signed in to. To sign in, run `claude auth login` or `codex login` in a terminal.

**With a key:** open **API settings**, pick a tab, then type or paste a key. **Check key & list models** shows whether the key works and which models you can choose.

| Provider | Default model | Environment variable (optional) |
| --- | --- | --- |
| Gemini | `gemini-4-hydrogen` | `GEMINI_API_KEY` |
| Codex (OpenAI) | `gpt-6.3-astra` | `OPENAI_API_KEY` |
| Claude | `claude-sonnet-5-6` | `ANTHROPIC_API_KEY` |

- Keys are kept in Windows Credential Manager as `Goa-Gen AI MIDI/<provider>`. They are never written to projects. **Clear** removes a key.
- Switch on several providers to use them together. They run at the same time and share the tracks. If one fails or leaves a track empty, you keep the rest. Each provider can charge for its request.
- Gemini always needs an API key.
- Point at **Gemini**, **Codex** or **Claude** to see what is left and what the last generation used. Through the Claude Code and Codex apps this is a percentage of each plan limit, compared before and after, so other work on the same account in that time is included. With an API key it is the number of tokens, because providers do not tell a key what is left.

## Artist styles

Picking an artist fills in a direction only if the text box is empty or still holds a preset. Names you type are recognised and replaced before anything is sent.

An artist preset sends style notes and asks for a new motif. It does not send songs or melodies. The plugin then moves about one note in every four to a neighbouring note of the scale, so the result also differs from what the model wrote. This applies to every track except Pad, Drone and lines with fewer than three different notes. There is no comparison with released music, so listen before you publish.

## Details

- Notes sit on a 1/32 grid. MIDI files use 960 PPQ. Notes from 1.x projects are converted when they load.
- The preview synth has 64 voices, processed eight at a time with SIMD (`wide`).
- MIDI channels: 1 Lead, 2 Bass, 3 SeqBass, 4 ArpBass, 5 Arp, 6 303/ACID, 7 Pad, 8 Synth, 9 Sequence, 12 FX, 11 Drone. FX skips channel 10 because General MIDI players use it for drums.

## Build

Needs stable Rust (MSVC), the Visual Studio C++ build tools and CMake. `.\build.ps1` runs the tests, builds with Cargo and writes both plugin files to `target\bundled`. It does not install them.

## Contact

For any suggestions feel free to contact me: dakagoaprojects@gmail.com or https://dakagoa.com/

## License

Copyright (C) 2026 David Jeremic. Free software under the [GNU General Public License](LICENSE), version 3 or later, without any warranty. You can use, share and change it. If you pass on a changed version, publish its source under the same license.

This is an independent project. It is not made or endorsed by Google, OpenAI, Anthropic or any artist named in it.
