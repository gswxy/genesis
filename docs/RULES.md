**English** · [简体中文](RULES.zh-CN.md)

# Rules of the world · finite-ports-2

The normative transition is [Core](../src/lib.rs), [plan](../src/dynamics.rs) and [settle](../src/settlement.rs) with [the frozen configuration](../config/rules.json). Units below are integer model units. Every operation takes one tick unless stated. Heat leaves the usable boundary immediately.

## Space, initial conditions and time

The planet maps a 256 by 256 finite square onto a globe for viewing. Increasing x goes east and increasing y goes south. Positions use `x + 256*y`. Orthogonal neighbors only. Neither the seam nor the poles create edges. Elevation and local conditions affect real transitions. Lighting effects in the viewer have no input path.

For a cell, let `N(s)` be the low byte of the addressed stream at tick zero, index `floor(x/s)+256*floor(y/s)` and lane s. Each division of nonnegative quantities rounds down. Local height is `h=floor((3*N(16)+2*N(4)+N(1))/6)`. Start with bed `48+h/8`, soil `12+N(8)/16`, fluid `6+(255-h)/12`, loose `16+N(2)/32`, power 192. Every remaining inventory, word, register, pending transfer, connection and event starts empty. Local assembly begins only after step zero.

`noise` combines the seed with tick, address and lane using wrapping 64-bit products, XOR and the SplitMix64 finalizer. Lane 1 proposes binding, direction and nibble, 4 governs weathering, 67 copying errors, 77 assembly orientation. Rank uses actor ID plus 777. The mixer is deterministic and offers no cryptographic unpredictability. Reusing the same lane couples some outcomes.

One step is 337.5 world seconds. A day has 256 steps. A committed step targets 11.25 real seconds. Every row advances one position per 16-cell block each step, selecting `(tick+5*y) mod 16` within it. The light phase is `(tick + floor(256*x/side)) mod 256`. Incident energy on a visit is `max(0,96−abs(phase−128)) * (12+floor(h/24)) / 96` using floor division. Only the part that fits the field capacity 512 enters the budget. There is no calendar-triggered unlock, season, precipitation or population controller.

## Order and accounting

1. Read one immutable state. Each occupied site proposes at most one instruction and each visited site at most one contact or drift. Apply intake, register changes, aging and maintenance in ascending address order.
2. Deliver packets from the preceding step. Excess charge dissipates. Visit the environment, absorb sunlight and dissipate one field unit when possible.
3. Settle competing requests in increasing addressed rank, then site and ID. Recheck the current budget, slot, identity and contact. Failure does not refund earlier decoding. A failed motion can cause wear. Expire inactive outgoing connections after settlement.
4. Reconcile touched cells and every moving object. Independently recount all stock and check geometry every 64 ticks, on save and on restoration. A failed inventory check undoes the changed state. The service records a fault and stops advancement. Nothing mints a balancing entry.
5. Only then may the separate detector inspect the result. A browser, bookmark or classification never consumes a random draw or changes spending.

Mass is the sum of subsurface, surface, mobile, free, in transit, assembled, dormant, debris and external constructions. Assembled and dormant stock each count symbols plus cargo once. Energy counts field, structures and in-flight charge. At every step `mass − initial_mass = 0` and `energy − initial_energy − absorbed + heat = 0`. Integer remainders stay untransferred. No external material exchange is defined.

## Environment

- During a visit, in order, convert at most one per rule. Wet debris → soil costs 2. Fixed material → debris costs 1 on 1/8 of draws. Bed → soil with at least two fluid costs 2 on remainder 1 modulo 32. Wet soil → loose costs 1 if loose <24 and light >2. In darkness loose → bed passively on remainder 2 modulo 16. Halve signal and reduce trail by one to a floor of zero.
- Binding needs at least 8 field charge, 2 fluid and 1 loose unit at planning. Per eligible visit the random test is 1/4096 at a free site and 1/8 at an occupied one. A non-full, unconnected site may bind a uniformly drawn four-bit symbol. An empty receiver starts with one symbol, a new ID, a direction and cleared registers. Binding spends 1 loose unit and 3 field charge, stores up to 1 in the receiver and dissipates the rest. A free contact has source zero.
- Without a binding proposal, a random orthogonal neighbor may receive a packet if the source has fluid and power ≥2, the height difference is <100 and `height + 4*fluid` falls by more than four. One fluid and one charge travel for one step and one charge dissipates.

## Local structures and the instruction set

A structure occupies a site, has 1–16 four-bit symbols and may hold four units of cargo. It absorbs up to `3 + 2*has(7) + has(11)` from its own field per step, limited by the field and a storage ceiling of 128. A seal (11) at charge ≤3 allows dormancy. Charging to ≥12 wakes a dormant structure and costs 3. Maintenance consumes one unit per step, plus one on even steps for length >8 and one every third step when linked. Dormancy replaces this with one per eight steps phased by ID. Maintenance draws only available charge. At zero, wear increases by 7 or by 3 in dormancy. With charge it rises by 1 every eight phased steps. Wear ≥960 terminates a structure. All symbols and cargo become local debris, stored energy returns to the field up to its ceiling and excess becomes heat. IDs are never recycled.

With power, a non-dormant structure free of an incoming construction link decodes one symbol, advances its cyclic instruction pointer and dissipates 1. The copy cursor is independent. Costs in the table are additional. “Forward” means one orthogonal site along the current direction. A missing neighbor prevents a forward request. A barrier is an absolute elevation difference over 108 or ≥8 fixed units at the destination. Where indicated a barrier blocks the action.

| Code | Operation and observable effect | Conditions and extra cost |
| --- | --- | --- |
| 0 | Pass | Decode only |
| 1 | Write the cursor symbol forward and couple the two ends | Barrier blocks. Spend 2 source charge and the ordinary binding cost at destination. Requires a vacant site with no existing outgoing link or an attached receiver with a vacant slot. |
| 2 | Advance copy cursor modulo length | Decode only |
| 3 | If cursor is nonzero, resume at the first instruction on the next tick | No inner loop |
| 4 | Release the outgoing link | No effect without a link |
| 5 | Turn one quarter clockwise | Requires no link |
| 6 | Move the same ID forward | Requires no link, vacancy, some fluid and no barrier. A blocked request adds 3 wear. Pay `1 + floor((length+cargo)/4) + floor(abs(Δh)/40)`. |
| 7 | Relay charge to the forward field | Barrier blocks. Pay 5, send 4 for next step and dissipate 1. Passive aperture bonus applies whenever present. |
| 8 | Add `clamp(32+sensor/4+memory,1,127)` to forward signal, saturate at 255 | Barrier blocks. Pay 2. |
| 9 | Sense along a ray | Consecutive 9s set reach 1–4. Pay 1 for each probe including a blocked one. Stop on depleted power, edge, barrier relative to origin, or after sampling an occupied site. |
| 10 | Turn left if `(sensor−64)*sign(coupling)+memory < 0` | Requires no link |
| 11 | Seal and increase aperture | Passive. Its decoding still costs 1. |
| 12 | Move one loose unit from forward field into cargo | Barrier blocks. Need spare capacity and stock. Pay 2. |
| 13 | Put one cargo unit into forward fixed matter and set trail to 255 | Requires cargo and a neighbor. Can deposit against a barrier. Pay 1. |
| 14 | Shed last symbol to local debris, or terminate at length 1 | Requires no link. Pointers reduce modulo new length. |
| 15 | Update private trace and coupling | Pay 2 if available. No update otherwise. |

A successful write faces the new receiver in the source direction. A selected bit flips on 1/128 of address draws. The two ends stay attached until a cut, termination or expiration nine steps after the last write. Receivers pay maintenance and cannot decode while attached. Repetition, omission, new local material and breakage can change the string, even when a classifier cannot follow it. No runtime register, memory, or acquired coupling is copied.

For each visible distance r, add `floor((signal+trail+min(loose,32)+floor(fieldPower/4))/r²)`. Clip the sum at 255. Store the previous reading separately. Operation 15 adds `sign(sensor−previous)*sign(memory)` to coupling, clipped to [−96,96]. Then set memory to `(3*memory + sensor − 64)/4`, truncating toward zero and clipping to [−128,127]. Both values are individual. Consequences can affect later movement and signals. These are engineered primitives. Evidence of a particular strategy, improvement or communication requires additional controls.
