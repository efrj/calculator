# OmniCalc — Rust + Tauri v2 Cross-Platform Calculator

**OmniCalc** (`io.github.efrj.Calculator`) é uma calculadora desktop nativa de altíssima precisão e desempenho construída com **Rust** e **Tauri v2**, projetada para superar a **Calculadora do Windows**, o **GNOME Calculator** e o **XFCE Galculator** em precisão matemática, recursos avançados, ergonomia e leveza.

Compatível nativamente com **Windows** (`.exe` NSIS / `.msi`), **macOS** (`.app` / `.dmg` Universal) e **Linux** (**Flatpak**, `.AppImage`, `.deb`, `.rpm`).

---

## Por que o OmniCalc supera as calculadoras padrão?

| Recurso | OmniCalc (Rust + Tauri) | Windows Calculator | GNOME Calculator | XFCE Galculator |
| :--- | :---: | :---: | :---: | :---: |
| **Aritmética Decimal Exata (128-bit)** (`0.1 + 0.2 = 0.3` sem erro IEEE-754) | **Sim** | Sim | Sim | Não (`double`/`quad` float) |
| **Síntese Automática de Frações Exatas** (`1/3 + 1/6 → 1/2`) | **Sim** | Não | Parcial | Não |
| **Trigonometria Exata em Ângulos Notáveis** (`sin(180°) = 0`, `tan(90°) = Assíntota`) | **Sim** | Parcial | Parcial | Não (`1.22e-16`) |
| **Smart Scratchpad / Fita ao Vivo** (variáveis `x = 120`, `%` contextual, `sum`, `avg`) | **Sim** | Não | Não | Não |
| **Modo Pilha RPN de Engenharia** (com 32 níveis de `UNDO` e `%Δ`) | **Sim** | Não | Não (removido/limitado) | Sim (sem `UNDO` multi-nível) |
| **Gráficos 2D Interativos** (Derivada `f'(x)`, Integral `∫[a,b]`, Raízes & Extremos) | **Sim (Multi-OS)** | Apenas Windows | Não | Não |
| **Programador 64-bit Real** (Matriz clicável de 64 bits, `QWORD/DWORD/WORD/BYTE`, Signed/Unsigned, `BSWAP`, `popcnt`, `CLZ`) | **Sim** | Sim (sem `popcnt`/`CLZ`/`BSWAP`) | Sem matriz clicável 64-bit | Básico |
| **Conversor Universal (14 categorias)** com equivalência simultânea em todas as unidades + SI vs IEC (`GB` vs `GiB`) | **Sim** | Apenas 1-para-1 | Apenas 1-para-1 | Não |
| **Finanças (Juros Compostos + Tabela SAC e Price) & Datas (Dias Úteis Seg–Sex)** | **Sim (Price + SAC + Datas)** | Apenas Datas | Apenas Finanças básicas | Não |
| **Modo Compacto "Always on Top"** + 4 Temas (`Dark`, `Light`, `Nord`, `OLED`) + Bilíngue (`PT-BR` / `EN`) | **Sim** | Parcial | Não | Não |

---

## Principais Módulos (`Ctrl+1` a `Ctrl+7`)

1. **Científica & Padrão (`Ctrl+1`)**
   - Parser algébrico completo com multiplicação implícita (`2pi`, `3(4+5)`, `2sin(30)`), precedência matemática rigorosa (`-2^2 = -4`, `2^3^2 = 512`), literais mistos (`0xFF + 0b1010`), combinatória (`nCr`, `nPr`, `n!`, função Gamma para não-inteiros), `gcd`, `lcm`, modos `DEG / RAD / GRAD` e porcentagens contextuais (`100 + 15% = 115`).
2. **Smart Scratchpad / Fita Inteligente (`Ctrl+2`)**
   - Bloco de notas matemático multi-linha inspirado em Soulver/Numi: atribua variáveis (`salario = 8500`), referencie linhas (`ans`, `l1`), adicione comentários (`#`) e calcule subtotais por bloco (`sum`, `avg`, `grand_total`).
3. **Pilha RPN (`Ctrl+3`)**
   - Pilha RPN dedicada (`X, Y, Z, T, S5...`) mantendo precisão decimal exata, `ENTER/DUP`, `SWAP (x↔y)`, `DROP`, `ROLL↓`, `ROLL↑`, `UNDO` (32 snapshots) e variação percentual `%Δ`.
4. **Gráficos 2D Interativos (`Ctrl+4`)**
   - Plotagem simultânea de múltiplas funções em Canvas High-DPI com Pan & Zoom no cursor, detecção automática de assíntotas descontínuas (`tan(x)`, `1/x`), cálculo numérico da derivada `f'(x)`, área sombreada da integral definida `∫[a,b] f(x) dx` (Regra de Simpson) e inspeção de raízes e extremos locais.
5. **Programador 64-bit (`Ctrl+5`)**
   - Inteiros `u64`/`i64` processados 100% em Rust (sem truncamento de 53 bits do JavaScript!), exibição simultânea em `HEX`, `DEC`, `OCT`, `BIN` e `ASCII`, matriz interativa de 64 bits clicáveis, tamanhos `QWORD (64)`, `DWORD (32)`, `WORD (16)`, `BYTE (8)`, complemento de 2 (`Signed`/`Unsigned`), `ROL`, `ROR`, `BSWAP`, `NAND`, `NOR`, `popcnt`, `CLZ` e `CTZ`.
6. **Conversor Universal (`Ctrl+6`)**
   - 14 categorias (Comprimento, Massa com `@` Arroba, Temperatura, Dados SI `KB..PB` e IEC `KiB..TiB`, Tempo, Velocidade, Área com Alqueire Paulista, Volume, Energia, Potência `W/cv/hp`, Pressão, Ângulo, Frequência e Consumo `km/L ↔ L/100km ↔ mpg`) exibindo todas as unidades equivalentes simultaneamente.
7. **Finanças & Datas (`Ctrl+7`)**
   - **Juros Compostos** com tabela anual de evolução patrimonial.
   - **Simulador de Financiamento** comparando **Tabela SAC** e **Tabela Price** parcela a parcela.
   - **Calculadora de Datas** com decomposição exata (anos, meses, dias), contagem de **dias úteis (Seg–Sex)** e soma/subtração de períodos.

---

## Atalhos de Teclado

| Atalho | Ação |
| :--- | :--- |
| `Ctrl+1` .. `Ctrl+7` | Alterna instantaneamente entre os 7 modos |
| `Ctrl+H` | Abre/fecha a gaveta lateral de Histórico & Memórias Nomeadas |
| `Ctrl+T` | Ativa/desativa **Fixar Sempre no Topo** (*Always on Top*) |
| `Enter` | Avalia expressão / Empilha no modo RPN |
| `Esc` | Limpa a entrada atual |

---

## Arquitetura do Projeto

```text
calculator/
├── crates/calc-core/        # Engine matemática pura em Rust (100% testada, zero dependência de GUI)
│   └── src/
│       ├── lexer.rs         # Tokenizador Unicode, bases 0x/0b/0o e multiplicação implícita
│       ├── parser.rs        # Parser AST recursivo com precedência algébrica exata
│       ├── evaluator.rs     # Avaliador híbrido Decimal 128-bit + Científica + Frações contínuas
│       ├── scratchpad.rs    # Avaliador multi-linha com variáveis e agregadores
│       ├── rpn.rs           # Máquina de pilha RPN com histórico de Undo
│       ├── programmer.rs    # Engine inteira 64-bit Signed/Unsigned e operações bit-a-bit
│       ├── graph.rs         # Amostrador vetorial 2D, raízes, extremos, derivada e Simpson
│       ├── units.rs         # Conversor multi-categoria SI/IEC/Afim/Inverso
│       └── finance_date.rs  # Juros compostos, Price, SAC e aritmética de datas Chrono
├── src-tauri/               # Backend nativo Tauri v2, estado persistente e ícones multiplataforma
├── ui/                      # Frontend modular leve em ES Modules + CSS Variables (4 temas, zero bloat)
├── packaging/
│   ├── assets/              # Ícone vetorial mestre SVG (1024x1024)
│   ├── linux/               # Freedesktop .desktop & AppStream .metainfo.xml
│   └── flatpak/             # Manifestos Flatpak (org.gnome.Platform 47) & script build-flatpak.sh
└── .github/workflows/       # Pipeline CI/CD para Windows, macOS e Linux + Flatpak
```

---

## Como Compilar e Executar

### Pré-requisitos
- **Rust** (`1.77.2+`) & **Cargo**
- **Tauri CLI v2**: `cargo install tauri-cli --version "^2.0.0" --locked`
- Dependências de sistema do WebView nativo:
  - **Windows**: Microsoft Edge WebView2 (já incluso no Windows 10/11) + Build Tools C++
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Linux**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

### Desenvolvimento & Testes
```bash
# Rodar a suíte de testes unitários da engine matemática
cargo test -p calc-core

# Iniciar o aplicativo em modo de desenvolvimento
cargo tauri dev

# Gerar instaladores nativos da plataforma atual (.msi/.exe no Windows, .dmg/.app no macOS, .deb/.rpm/.AppImage no Linux)
cargo tauri build
```

### Empacotamento e Instalação via Flatpak (Linux — GNOME, XFCE, KDE, etc.)
```bash
# Gera OmniCalc.flatpak e instala para o usuário atual
chmod +x packaging/flatpak/build-flatpak.sh
./packaging/flatpak/build-flatpak.sh --install

# Executar via Flatpak
flatpak run io.github.efrj.Calculator
```

---

## Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE) para mais detalhes.
