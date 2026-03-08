# algo_rythmic_ctrl

Live coding assistant for [strudel.cc](https://strudel.cc) algorave performances, powered by Groq's compound AI model.

**License:** MIT

## What it does

- **Generate** strudel.cc patterns from natural language descriptions
- **Validate** code syntax before pasting into the strudel.cc browser REPL
- **Fix** broken patterns automatically
- **Update** existing patterns with change descriptions
- **Knowledge base** -- load your set files so the AI understands your style and current tracks

## Setup

1. Get a Groq API key from [console.groq.com](https://console.groq.com)
2. Copy `.env.example` to `.env` and add your key:
   ```bash
   cp .env.example .env
   # edit .env and set GROQ_API_KEY
   ```
3. Build:
   ```bash
   cargo build --release
   ```

## Usage

### Interactive REPL (live performance mode)

```bash
algo_rythmic_ctrl --set ./my_set/
```

Commands inside the REPL:

| Command | Description |
|---------|-------------|
| `:gen <description>` | Generate a new pattern |
| `:fix <code>` | Fix broken strudel code |
| `:update <description>` | Update the last code with changes |
| `:validate <code>` | Check syntax locally |
| `:load <file>` | Add a file to the knowledge base |
| `:set` | List loaded set files |
| `:history` | Show conversation history |
| `:clear` | Reset conversation |
| `:help` | Show available commands |
| `:quit` | Exit |

Bare text (no `:` prefix) is sent as a freeform chat message.

### Direct commands

```bash
# Generate
algo_rythmic_ctrl generate "acid bassline in c minor with 808 drums"

# Validate
algo_rythmic_ctrl validate 'note("c3 eb3 g3").s("sawtooth").lpf(800)'

# Fix
algo_rythmic_ctrl fix 'note("c3 eb3 g3".s("sawtooth")'

# Update
algo_rythmic_ctrl update --code 'note("c3 eb3").s("piano")' "add reverb and make it faster"

# Any command with set context
algo_rythmic_ctrl --set ./my_set/ generate "variation on track 3"
```

## Installation

```bash
git clone https://github.com/SampleBias/algo_rythmic_ctrl.git
cd algo_rythmic_ctrl
cp .env.example .env
# Edit .env and add your GROQ_API_KEY
cargo build --release
```

The binary will be at `target/release/algo_rythmic_ctrl`.

## License

MIT License — see [LICENSE](LICENSE) for details.
