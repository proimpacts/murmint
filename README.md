<div align="center">

<img src="docs/images/banner.webp" alt="Murmint" width="100%">

[Download](https://murmint.app/download) · [Docs](https://docs.murmint.app) · [Discord](https://discord.gg/MEfdzfyARV)

</div>

> [!IMPORTANT]
> **Murmint is in closed alpha.** To use the ready-made installer, [sign up for the alpha](https://murmint.app/download) with your Discord account. You're also free to [build it yourself](#building-it-yourself) from this code. Expect bugs and changes while it's in alpha.

<br>

Hold <kbd>Ctrl</kbd>+<kbd>Win</kbd>, say what you want to say, let go. Murmint types it into whatever app you're in, without the "um"s, with the punctuation, and with the bit where you changed your mind already fixed.

<img src="docs/images/demo.gif" alt="Saying a message out loud and Murmint typing a clean version into a chat" width="100%">

Speech runs free on your own PC with Murmint's own speech models: Murmint 1, or Murmint Edge if you want it faster and better with accents. You pick which to download when you set up, and can delete either later. For formatting it works with whichever AI you already pay for (OpenAI, Claude, Groq, Cloudflare, Gemini, OpenRouter and others), picked automatically or by price, or with **Murmint Flux**, Murmint's own formatting model that runs on your PC for free.

## A look around

<table>
<tr>
<td width="50%"><img src="docs/images/showcase-app.webp" alt="Home"></td>
<td width="50%"><img src="docs/images/showcase-models.webp" alt="Models and History"></td>
</tr>
<tr>
<td><img src="docs/images/showcase-apps.webp" alt="Styles per app"></td>
<td><img src="docs/images/showcase-writing.webp" alt="Writing and vocabulary"></td>
</tr>
</table>

<img src="docs/images/showcase-pill.webp" alt="The little pill that shows while you talk" width="100%">

## What it's good at

Talking the way you actually talk. Pauses don't turn into full stops, and "twenty two thousand" comes out as 22,000.

It also knows where you're typing. A Slack message stays short, an email gets a greeting and a sign-off, and anything you say to ChatGPT, Claude or Cursor comes out as a tidy, numbered prompt.

## Getting started

1. Grab the installer from [murmint.app/download](https://murmint.app/download).
2. During setup, pick your speech model: **Murmint 1**, **Murmint Edge** (faster and better with accents), both, or skip to use an AI provider instead. You can download or delete either later under **Models**.
3. For formatting, open **Models** and paste an API key (Cloudflare and Groq both have free tiers), or download **Murmint Flux** under **Models > Formatting** to format on your PC for free.
4. Click into any text box, hold <kbd>Ctrl</kbd>+<kbd>Win</kbd> and talk.

Windows might show a SmartScreen warning because the installer isn't signed yet. **More info → Run anyway** gets past it.

## Building it yourself

You'll need Node.js 20+, Rust and the Visual Studio C++ build tools.

```bash
npm install
npm run engine  # build the Rust engine (also runs automatically before npm start if missing)
npm start       # run it
npm run dist    # make the installer
```

The heavy lifting is done by a small Rust engine in `engine/`; the Electron part only draws the windows. There's more in [how it works](docs/how-it-works.md).

## Thanks

Murmint was developed in a private repository before being opened up here. It's made by [proimpacts](https://github.com/proimpacts), who designed, directed and tested it and wrote about 60% of the code; the other 40% was written with [Claude](https://claude.com).

It stands on [nnnoiseless](https://github.com/jneem/nnnoiseless) (RNNoise) for noise reduction, [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [Serde](https://serde.rs), [fancy-regex](https://github.com/fancy-regex/fancy-regex) and Microsoft's [windows-rs](https://github.com/microsoft/windows-rs) in the engine, [Electron](https://www.electronjs.org) for the app, [tao](https://github.com/tauri-apps/tao) and [wry](https://github.com/tauri-apps/wry) for the installer, the [Inter](https://rsms.me/inter/) font and Microsoft's [Fluent icons](https://github.com/microsoft/fluentui-system-icons).

## Models and providers

These are the models Murmint makes itself, each under its job in **Models** with a Download and a Delete button. Murmint also works with the AI providers you add there, and picks **Automatic** (the best model you've set up), **Cheapest**, or the one you choose. If a model you picked fails, it tries a similar one, then the cheapest.

| Model | What it does | Status |
|---|---|---|
| **Murmint 1** | Turns your voice into text on your own PC. Free, private and works offline. Built on OpenAI's [Whisper](https://github.com/openai/whisper) Tiny, run by [whisper.cpp](https://github.com/ggml-org/whisper.cpp). | The default speech model |
| **Murmint Edge** | A faster speech model that handles accents and different pronunciations better. Free, private and works offline, in English, Chinese, Japanese, Korean and Cantonese. Built on [SenseVoice](https://github.com/FunAudioLLM/SenseVoice) Small, run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx). | New, optional download |
| **Murmint Flux** | Formats what you say on your own PC: punctuation, fillers, lists and layout. Free, private and works offline. Built on LiquidAI's [LFM2.5-230M](https://huggingface.co/LiquidAI/LFM2.5-230M) (LFM Open License v1.0), run by [llama.cpp](https://github.com/ggml-org/llama.cpp). It's small, so a cloud provider still writes better. | New in 5.1, optional download under Formatting |

## Contributors

The people who have built and improved Murmint. Pull requests are welcome; if one is merged, you're added here.

| Contributor | What they did |
|---|---|
| [proimpacts](https://github.com/proimpacts) | Created Murmint: design, direction, testing and most of the code |
| [cooperhines](https://github.com/cooperhines) | [#1](https://github.com/proimpacts/murmint/pull/1): fixed bugs across privacy, dictation, text insertion, the clipboard, formatting, providers, the installer and data safety, and added automated tests |

## License

[GPL-3.0](LICENSE)
