# WaveDrom test page

Diagrams written in ` ```wavedrom ` blocks. Marky draws them; GitHub shows them as code unless you use
**File → Export for GitHub…**, which turns each one into an SVG image. In both, the source is folded
away under **Show code**.

## Timing: a simple handshake

```wavedrom
{ signal: [
  { name: "clk",  wave: "p.......|..." },
  { name: "req",  wave: "0.1....0|..." },
  { name: "ack",  wave: "0...1...|0.." },
  { name: "data", wave: "x.=....x|...", data: ["payload"] }
]}
```

## Timing: a 68000-style read cycle, with groups, arrows and a header

```wavedrom
{ signal: [
  { name: "CLK",   wave: "p......." },
  ["Address",
    { name: "A23-A1", wave: "x.=....x", data: ["address"] },
    { name: "/AS",    wave: "1..0...1", node: "...a...." },
    { name: "R/W",    wave: "1......." }
  ],
  ["Data",
    { name: "/UDS /LDS", wave: "1..0...1" },
    { name: "/DTACK",    wave: "1....0.1", node: ".....b.." },
    { name: "D15-D0",    wave: "z.....=z", data: ["data"], node: "......c." }
  ]
],
  edge: ["a~>b wait for /DTACK", "b->c data valid"],
  head: { text: "Read cycle (simplified)", tick: 0 },
  foot: { text: "S0 … S7" },
  config: { hscale: 2 }
}
```

## Timing: buses, gaps and the other wave characters

```wavedrom
{ signal: [
  { name: "clk",     wave: "P.....|...." },
  { name: "pclk",    wave: "n.....|...." },
  { name: "bus",     wave: "x.345x|=.x.", data: ["A", "B", "C", "D"] },
  { name: "states",  wave: "01.zx=ud.23", data: ["idle", "x", "y"] },
  {},
  { name: "enable",  wave: "0.1...|..0." },
  { name: "valid",   wave: "l.h.l.|h..l" }
]}
```

## Register: a 16-bit control register

```wavedrom
{ reg: [
  { bits: 1, name: "EN",   attr: "on" },
  { bits: 1, name: "IE",   attr: "irq" },
  { bits: 2, name: "MODE", attr: ["00 off", "01 slow", "10 fast"] },
  { bits: 4 },
  { bits: 4, name: "DIV",  attr: "clock divider", type: 4 },
  { bits: 3, name: "RES",  type: 1 },
  { bits: 1, name: "BUSY", attr: "RO", type: 2 }
], config: { hspace: 800 } }
```

## Register: 32 bits over two lanes

```wavedrom
{ reg: [
  { bits: 7,  name: "opcode",    attr: "OP-IMM" },
  { bits: 5,  name: "rd",        attr: "dest" },
  { bits: 3,  name: "funct3",    attr: ["ADDI", "SLTI", "ANDI"] },
  { bits: 5,  name: "rs1",       attr: "src" },
  { bits: 12, name: "imm[11:0]", attr: "I-immediate", type: 3 }
], config: { lanes: 2, hspace: 600 } }
```

## Logic: gates from an expression

```wavedrom
{ assign: [
  ["out", ["|", ["&", "a", "b"], ["^", "c", ["~", "d"]]]]
]}
```

## Inside a list and a quote

- A diagram indented under a list item:

  ```wavedrom
  { signal: [{ name: "clk", wave: "p...." }, { name: "irq", wave: "0.10." }] }
  ```

> And one inside a quote:
>
> ```wavedrom
> { signal: [{ name: "sel", wave: "01..0" }] }
> ```

## Broken on purpose

This one is missing a comma after `"clk"`, so it should stay as code with a red note above it, and
Export for GitHub should list it as left as code.

```wavedrom
{ signal: [ { name: "clk" wave: "p..." } ] }
```

## Normal code is unaffected

```js
const unchanged = true;
```
