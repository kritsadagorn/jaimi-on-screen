# Skills: your own calculators

Every job has its own sums: a commission rule, a tax rate, overtime, shipping. A skill teaches Jaimi one of them. After that, type its name and the numbers, and Jaimi works it out exactly, every time, with no AI and no internet.

Thai: [skills.th.md](skills.th.md)

## The easiest way: ask, then keep it

No formula to write. Ask Jaimi as usual:

```
vat 5000 wht 3%
```

Jaimi works it out both ways, for an amount before VAT and one with VAT in it:

```
5,200.00

If 5,000.00 is before VAT
Before VAT  5,000.00
Withheld 3%  150.00
VAT 7%  350.00
Net  5,200.00

If 5,000.00 includes VAT
Before VAT  4,672.90
Withheld 3%  140.19
VAT 7%  327.10
Net  4,859.81
```

Under the answer, press **Keep as a skill**. Jaimi asks what to call it; type a short name like `work tax` and it's saved. From then on:

| Type | |
|---|---|
| `work tax 5000` | The same sum, 3 % withheld |
| `work tax 5000 5%` | 5 % withheld this time |

The button shows under tax answers and under sums of two or more steps, like `5000 / 1.07 × 3%` (the biggest number becomes the one you type). Ask the AI a sum in words, like `15% commission on 10000 minus 3% tax, how much?`, and its answer has **Make it a skill**, which has the AI write one from your question, once (as in [In your own words](#in-your-own-words-ai-writes-it-once)).

## One formula

Type into the chat:

```
make a skill: shipping = weight × 20 + 30
```

Jaimi shows a test run. Press **Save this skill**, and from then on:

```
shipping 3
```

answers `shipping  90.00`.

Any word in the formula that isn't a number becomes a number you type, in the order the words first appear:

```
make a skill: overtime = salary / 240 × hours × 1.5
```

```
overtime 24,000 10      ->  overtime  1,500.00
```

No AI is needed for this, so it works with AI turned off.

## A few steps, one per line

When you want to see how the answer was worked out, write one step per line. Put the name first, then the steps; press <kbd>Shift</kbd>+<kbd>Enter</kbd> for a new line:

```
make a skill: work tax
before VAT = amount / 1.07
tax 3% = before VAT × 3%
VAT = before VAT × 7%
pay = before VAT + VAT - tax 3%
check: 5000 = 4859.81
```

- A step can use the steps above it by their names, exactly as written.
- The last step is the answer, shown large. The others are listed under it.
- `check:` is a worked example: what you'd type, then the answer you know is right. Jaimi tries it before saving and tells you when the skill doesn't agree. Add one whenever you have a real example.

## In your own words (AI writes it once)

Describe how you work it out, and give an example with its answer if you have one:

```
make a skill: commission is 15% of the first-year premium, 20% for health insurance, minus 3% tax. e.g. 10000 health = 1940
```

The AI writes the skill, Jaimi checks it against your example, and if they don't agree it sends the AI what went wrong, up to three times. You see a test run before anything is saved. To change it, reply starting with `fix`:

```
fix the tax is on the amount before VAT
```

This needs the AI once (Settings, AI). The AI on this computer handles simple skills; for ones with several kinds or cases, Claude or OpenAI do much better. After it's saved, the skill never uses the AI again.

## Using, sharing and deleting

| Type | What happens |
|---|---|
| `shipping 3` | Uses the skill |
| `shipping` | Says how to use it |
| `my skills` | Lists your skills |
| `share skill shipping` | Copies its recipe, to send to anyone |
| `delete skill shipping` | Deletes it |
| `how to make a skill` | A short version of this guide |

Your skills are also the first tab of **Everyday tools**, each with a copy button (to share) and a delete button.

To add a skill someone sent you, paste their text into the chat. Jaimi checks it and shows a test run; press **Save this skill** to keep it. A skill holds only arithmetic, so a shared one can't do anything but work out numbers.

Skills are kept as text files in `%APPDATA%\Jaimi\data\skills`.

## The full recipe

What Jaimi saves (and what you share) is a short text recipe. You can write one by hand, or change a saved one and paste it back in. This one works out withholding tax for three kinds of payment, for an amount with VAT and without:

```
jaimi-skill 1
Withholding | wht | THB
Amount = ?
Kind = ? service 3, advertising/ads 2, transport 1
[If {Amount} includes VAT]
Before VAT = Amount / 1.07
Withheld {Kind}% = Before VAT × Kind%
VAT 7% = Before VAT × 7%
Paid = Before VAT + VAT 7% - Withheld
[If {Amount} is before VAT]
Before VAT = Amount
check: 5000 service = 4859.81
```

Typing `wht 5000 ads` gives:

```
Paid  4,906.54 THB

If 5,000 includes VAT
Before VAT  4,672.90 THB
Withheld 2%  93.46 THB
VAT 7%  327.10 THB
Paid  4,906.54 THB

If 5,000 is before VAT
Before VAT  5,000.00 THB
Withheld 2%  100.00 THB
VAT 7%  350.00 THB
Paid  5,250.00 THB
```

Line by line:

| Line | Meaning |
|---|---|
| `jaimi-skill 1` | Always first. |
| `Withholding \| wht \| THB` | The name, the words that call it (comma separated), the unit. Only the name is required. |
| `Amount = ?` | A number typed each time. Several of these are filled in the order typed. |
| `Kind = ? service 3, advertising/ads 2, transport 1` | A kind you pick by naming it: `wht 5000 ads`. Each option ends with its number; `/` gives it shorter names. The first is used when none is named, and Jaimi says so under the answer. |
| `[If {Amount} includes VAT]` | A heading: the start of a case. Each case is shown under its heading. |
| `Withheld {Kind}% = ...` | `{name}` in a label or heading shows that value, like `Withheld 2%`. |
| `[If {Amount} is before VAT]` then `Before VAT = Amount` | A later case lists only the steps that are different. The rest are worked out the same way. |
| `check: 5000 service = 4859.81` | A worked example for the first case's answer. |

A rate that's usually one value but sometimes another: `Rate = ? 3%`. Then `work tax 5000` uses 3 % and `work tax 5000 5%` uses 5 % (a number with % after it is the rate; the others are the numbers typed).

Two more lines you can add: `about: what it's for` (shown in the list), and `decimals: 0` (2 is the default). `answer: <step>` makes another step of the first case the large answer.

### Formulas

| You write | Means |
|---|---|
| `+  -  ×  *  ÷  /` | add, subtract, multiply, divide |
| `^` | power: `1.05 ^ 12` |
| `( )` | do this first |
| `7%`, `Rate%` | a percent: `7%` is 0.07, `Rate%` is Rate / 100 |
| `round(x, 2)` | round to 2 decimals (`round(x)` to a whole number) |
| `floor(x)`, `ceil(x)` | round down, round up |
| `min(a, b, ...)`, `max(a, b, ...)` | the smallest, the largest |
| `abs(x)`, `sqrt(x)` | without its sign, square root |

Names are matched without case, and a name may contain spaces and Thai. `1,000` and Thai digits are fine.

A recipe can have up to 8 numbers typed, 4 kinds of 12 options each, 6 cases and 40 steps.
