# Threading on the report program

The follow-up the `->`/`->>` spike asked for: take the program ADR-050 got to 21
lines, rewrite its two pipelines with `->>`, and answer two questions — does it
read better, and is the first error still findable.

Both versions produce byte-identical output. The comparison is everything else.

## It does not read better here, and the numbers are small

| | plain | threaded |
|---|---:|---:|
| code lines (no blanks, no comments) | 13 | **18** |
| open parens | 45 | **46** |
| max nesting depth | 7 | **6** |

Threading **cost five lines and one paren** to remove one level of nesting and
one named intermediate (`ranked`, which the threaded version folds into the
chain). That is not the trade the feature is usually sold on.

The reason is the program rather than the macro: both pipelines are four steps.
A four-step chain written one step per line spends four lines to save three
nesting levels, and `->>` adds a paren pair per step at the same time as it
removes one. The advertised win needs chains long enough that the inside-out
read actually fails, and this program does not have one. **A program that would
is not among the four written so far**, which is worth knowing before an entry
argues from ergonomics.

## The first error is findable only when the step names are unique

Same fault injected into the third step of the output pipeline in both versions
— one argument too many to `join`:

```
plain      report.xs:22:10     the join call itself
threaded   report-threaded.xs:22:3    the ->> head; the fault is written on line 25
```

Off by three lines, pointing at the head of the chain. Recoverable, because the
message says `` `join` takes 2 argument(s), given 3 `` and there is exactly one
`join` in the pipeline. The name in the message does the work the position
stopped doing.

**That stops being true the moment a name repeats**, which for a chain over a
collection is the ordinary case rather than the exotic one:

```clojure
(->> [1 2 3]
     (map inc)
     (map inc "extra")     ; line 7 — the fault
     (join ","))
```

```
threaded   ambiguous.xs:5:3    the ->> head, on line 5
plain      ambiguous-plain.xs:3:9    the exact call
```

The message is `` `map` takes 2 argument(s), given 3 ``. There are two `map`
steps, on lines 6 and 7, and the diagnostic points at neither. Nothing in the
output distinguishes them; the only way to find it is to read the chain.

## Why, and what it is not

ADR-026 stamps a node the macro *built* as `Generated(call site)` and leaves a
node it passed through as `Source`. Threading builds the call form — that is the
entire feature — so the call's position is the arrow's, by design and not by
defect. The `fn` bodies inside the steps keep their own positions, which is why
a fault *inside* a step function still reports correctly; it is only the step
call that moves.

So this is not a bug to fix in the macro. Making the step keep its own span
means the expansion carrying provenance for a relocated argument, which is the
same mechanism the parked wallisp analysis
(`project-docs/docs/wallisp/project_incoming/feat_whitespace_sugar.md`) says
argument-moving sugar needs and layout sugar does not. That is a larger entry
than two prelude macros.

## What this argues

`ETHOS.md` puts error quality outside the priority ranking, as "the feedback
loop everything else depends on". On the evidence here threading spends some of
that and buys one nesting level on the only program available to measure. The
honest reading is that **the case for these two macros is not yet made by a
program**, in the way ADR-046 through ADR-050 were each made by one — and the
thing to wait for is a chain long enough that the nesting is what actually hurts.

The branch (`sugar-threading`) stays unmerged and unentered in `ADR.md` until
then. It is cheap to rebase and the tests come with it.
