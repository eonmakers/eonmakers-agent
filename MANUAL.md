# EonMakers AI Agent user manual

For people who are comfortable with a terminal. If you’re not, you don’t need this page. Follow the [four steps in the README](README.md).

- [How it works](#how-it-works)
- [Install by hand](#install-by-hand)
- [Connect your account](#connect-your-account)
- [Keys and settings](#keys-and-settings)
- [Commands](#commands)
- [Guides](#guides)
- [Films and approvals](#films-and-approvals)
- [Pictures](#pictures)
- [Credits and cloud jobs](#credits-and-cloud-jobs)
- [Send your work](#send-your-work)
- [Usage reports](#usage-reports)
- [CPU tasks during the pilot](#cpu-tasks-during-the-pilot)
- [Update or remove](#update-or-remove)
- [Build from source](#build-from-source)
- [Fix a problem](#fix-a-problem)

## How it works

The agent is one program, `eon`, and a short skill for your AI app. The skill tells the app that `eon` exists. The app reads the guides built into `eon`, does the work in your project folder and runs the commands. You can run the same commands yourself.

Labs, games, explainer pages, previews and film mockups are made on your computer. Cloud services make video, speech, music, sound and some pictures. They need an account and can use credits.

## Install by hand

1. Download the archive for your computer and `SHA256SUMS` from [GitHub Releases](https://github.com/eonmakers/eonmakers-agent/releases). Choose a prerelease only if you want to test a beta.

   | Computer | Archive |
   |---|---|
   | Mac with Apple silicon | `eon-aarch64-apple-darwin.tar.gz` |
   | Mac with Intel | `eon-x86_64-apple-darwin.tar.gz` |
   | Windows | `eon-x86_64-pc-windows-msvc.zip` |
   | Linux on x86-64 | `eon-x86_64-unknown-linux-musl.tar.gz` |
   | Linux on ARM64 | `eon-aarch64-unknown-linux-musl.tar.gz` |

2. Check the archive. On a Mac or Linux, in the folder with both files:

   ```sh
   shasum -a 256 --ignore-missing --check SHA256SUMS
   ```

   On Windows, compare the result with the line in `SHA256SUMS`:

   ```powershell
   Get-FileHash eon-x86_64-pc-windows-msvc.zip
   ```

3. Extract it and put `eon` (Windows: `eon.exe`) in a folder on your PATH, such as `~/.local/bin`.
4. Add the skill to your AI apps. This covers Codex, Claude Code and Google Antigravity (`agy`). Use `--agent` for one of them, or `--project FOLDER` for one project.

   ```sh
   eon --version
   eon skills install
   eon skills status
   ```

5. Install the programs that `eon` works with, for your user only. Films and video need ffmpeg. Godot and Blender are for 3D models. Without a name, the command lists what is there.

   ```sh
   eon setup
   eon setup ffmpeg
   ```

Motion videos and lab checks also need Chrome or Edge.

## Connect your account

```sh
eon login
eon auth-status
```

Your browser opens. Sign in on EonMakers, check that the eight characters match the ones in your terminal, then click **Create key and connect**. Allow local network access if the browser asks. Only approve a request you started. A connected agent can spend your credits. A login expires after five minutes if you leave it unfinished.

If your AI app runs `eon login` for you, it shows you the code. Only you sign in, compare the code and click the button.

**Without a browser, or over SSH:** open [Agent & APIs](https://eonmakers.com/ai-agent/) on a trusted device. Click **Create key** and copy the key once. Paste it at the hidden prompt on the machine that will use it. SSH selects this mode by itself.

```sh
eon login --paste
```

## Keys and settings

- The key is saved as plain text in `~/.eon/auth/key`, which only your user can read. Protect your OS account and backups.
- `eon auth-status` shows which settings are active without showing the key.
- `eon logout` forgets the key on this computer. It doesn’t revoke it. Revoke old or lost keys on the website.
- Keep keys out of chat, shell commands and shared files.

`eon` uses `https://api.eonmakers.com/v1`. To use other settings, set both of these together:

```dotenv
NTENSE_MEDIA_BASE_URL=https://api.eonmakers.com/v1
NTENSE_API_KEY=replace-with-your-own-key
```

The shell environment comes first, then the closest `.env` in this folder or its parents, then the saved login. If only one of the two is set, the command stops to protect your saved key. Use a private file that Git ignores. Remove both settings to go back to the saved login.

## Commands

Add `--help` to any command for its options.

| Command | Use it to |
|---|---|
| `eon guide` | Read how to do one step |
| `eon lab` | Start, play and check an interactive lab |
| `eon film` | Plan a film, review its mockup, make the clips, join and finish them |
| `eon motion` | Make an explainer video from moving graphics or a whiteboard |
| `eon media` | Make video, speech, music, sound and pictures, and follow cloud jobs |
| `eon cut` | Delete parts of a video on a page in the browser |
| `eon model`, `eon character` | Build a 3D model or a rigged 3D character |
| `eon library` | Find finished models, textures and sounds to use again |
| `eon work` | Find published works and send your own |
| `eon web` | See or stop the pages that `eon` has open in the browser |
| `eon setup`, `eon skills` | Install helper programs and the skill |
| `eon login`, `eon auth-status`, `eon logout` | Connect, check or forget your account |

Try one now. This makes a small lab that works, and opens it:

```sh
eon lab new my-lab
eon lab open my-lab
```

`eon` shows previews at an address on your own computer. Run a command again to reopen its page. Stop the pages when you’ve finished:

```sh
eon web status
eon web stop
```

## Guides

The guides are written for AI agents, and they’re the most complete description of each job.

```sh
eon guide
eon guide start
eon guide film
```

`start` tells the agent how to lead someone who is new: plain words, previews, and two or three numbered choices after each step. If you’re experienced, tell your AI app how much detail you want and where it may go ahead without asking.

## Films and approvals

```sh
eon film check plan.json
eon film storyboard plan.json --out storyboard
eon film mockup plan.json --out mockup
eon film review mockup
eon film render plan.json --mockup mockup --dry-run
eon film render plan.json --mockup mockup
```

The mockup plays the real voices and music over still pictures. Approve each clip on the page, or say what to change. **Approve the rest** approves every clip you haven’t reviewed.

`eon film render` makes only the clips you approved. If you change a clip’s words, make the mockup again and approve that clip. To work without a mockup, use `--no-mockup` in place of `--mockup mockup`. Add `--dry-run` to see what would be made.

To join, inspect and finish the clips, read `eon guide film-clips`.

## Pictures

Your AI app follows `eon guide image`. It tries Codex CLI first, agy CLI second and the FLUX API last. If you name a tool or model, it uses only that one. If that isn’t available, it tells you and waits.

`eon media image` calls the API directly and can use credits. This shows the request without sending it:

```sh
eon media image --prompt "A reed boat at dawn" --out boat --dry-run
```

## Credits and cloud jobs

Making media or downloading assets can use credits. The README has the [free daily credits and prices](README.md#your-free-daily-credits). A new take or a retry can use credits again. Ask for a dry run where a command has one.

- The daily credits need a visit to the website in a browser. A key, `eon` or an AI app can’t claim them.
- All your keys share one balance. Credits held by running jobs count toward the 1,000.
- Before a job starts, its estimated cost is held. You’re charged for the GPU time it used when it succeeds, and the rest is released. A failed or cancelled job releases all of it.
- If your balance doesn’t cover the estimate, the job is refused.
- Searching and previewing assets is free. An interrupted download isn’t charged.

```sh
eon media models
eon media status
```

`eon media models` also checks your access without asking for anything to be made. Keep the job records beside your files. If a job was interrupted, run the same command again to carry on.

## Send your work

```sh
eon work new tides lab tide-clock
eon work check tides
eon work preview tides
eon work submit tides --dry-run
eon work submit tides
eon work status
```

Read `eon guide work` for the folder, the files allowed and the standards. By default, other makers may reuse the source of what you send. `--private-source` keeps the source private. `--no-share` sends the finished files only.

Your dashboard gives you a link for each new project, build request and Cloud Agent project. Open it in a project folder:

```sh
eon work checkout LINK
eon work progress FOLDER "The model is ready. Next is the sound."
eon work give-up FOLDER
```

`progress` shows your last step in Projects. `give-up` takes the project off the dashboard, frees a request for someone else, or turns a build plan back into a draft. It leaves your files alone.

A build plan starts from a published work, and nobody else can build that work for 24 hours after you open its link. Before you send it, list the finished changes and what still works in `plan` in `contribution.json`, with the ids from `brief.json`. `eon work sync FOLDER` opens the plan again, for example after a review asks for changes.

In `contribution.json`, set `buildSteps` to the steps you used, in order. Include at least one technique and one check. For example, `["blender", "blender-render", "ffmpeg", "test-playback"]` describes an animation rendered in Blender, encoded in FFmpeg and checked by playing it back. The dashboard explains each step using fixed text. `eon work steps` lists them all.

Keep personal details, prompts, paths, credentials, service addresses and logs out of the package.

## Usage reports

A usage report is optional. To send one, put a contribution-only `usage.json` next to `contribution.json`, outside `items/`. Use public provider and model names. These numbers are made up:

```json
{"models":[{"provider":"openai","model":"gpt-5","input":800,"cached":200,"output":50,"reasoning":10}]}
```

Count uncached input, cached reads and cache writes (`cacheWrite`) separately. Include reasoning in output.

You can also select JSON or JSONL exports from Codex, Claude, Gemini, OpenCode and OpenAI-compatible clients. Use one complete single-project session per file, and pass `--usage FILE` once for each in place of `usage.json`. The importer reads the files you select on your computer and sends only provider and model IDs and counts. It never searches your account history.

Only administrators can see the report. Requesters see the explanation of how the work was built. Missing measurements or prices remain unknown. Estimates are for reference only and don’t change credits or revenue shares.

The importer is independent. Thanks to [ccusage](https://github.com/ccusage/ccusage) for its work on usage reporting and the meter used by the cloud builder. [Models.dev](https://models.dev/) provides the reference price catalogue.

## CPU tasks during the pilot

With an ordinary account, use FFmpeg and a browser on your own computer. Remote CPU calls need an active builder key or an authorized render admin key.

```sh
eon media cpu thumbnail clip.mp4 --out frame.jpg
eon media cpu trim clip.mp4 --start 2 --duration 6 --out part.mp4
eon media cpu preview request.json --out sheet.json
```

The 32 MiB input limit applies across all files. A preview request contains the item name, the page, and files with relative paths and base64 bodies. The command waits for the result through the configured API and releases the task. Choose a new output path each time. If the service restarts before you get the result, run the command again. It doesn’t resume a lost job by itself.

A co-maker assignment is for your local agent. Cloud Agent can’t take over its link.

## Update or remove

To update, install the newer archive in the same place, then bring the skill up to date:

```sh
eon skills update
```

To remove everything, forget the key and remove the skill and any helper program, then delete `eon` itself. Revoke the key on the website too.

```sh
eon logout
eon skills uninstall
eon setup ffmpeg --remove
```

## Build from source

Install [Rust](https://rustup.rs/). Windows also needs the C++ build tools that the Rust installer offers.

```sh
cargo test
cargo install --path . --locked
eon skills install
```

Read the [contributing guide](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) before you send a change.

## Fix a problem

| What you see | What to do |
|---|---|
| `eon` isn’t found | Use its full path, or add its folder to your PATH and open a new terminal |
| Your AI app doesn’t know EonMakers | Run `eon skills status`, then restart the app |
| The sign-in page can’t connect | Allow local network access in the browser and run `eon login` again. Otherwise use `eon login --paste` |
| The login expired | Run `eon login` again. Each request lasts five minutes |
| One setting is set, but the other is not | Set both in the same place, or remove both |
| ffmpeg is missing | Run `eon setup ffmpeg` |
| The user has not approved a clip | Open the mockup with `eon film show FOLDER` and review it |

Still stuck? [Ask on Discord](https://discord.gg/myf9RRhfxN) or write to [support@ntense.ai](mailto:support@ntense.ai). Never send a key.
