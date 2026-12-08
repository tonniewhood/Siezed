# Two-Week Plan — Dec 7 – Dec 20, 2026

> **Goal by Dec 20:** a C++ controller driving a vehicle inside a sim you built in Rust, in lockstep over UDP — plus Protohackers Prime Time passing in C.

**Budget:** ~20 hrs/week. Rough split below; the buffer is real, not optional.

| Track | Week 1 | Week 2 | Role |
|---|---|---|---|
| Rust — Siezed / `sim-core` | ~7 h | ~6 h | The world: dynamics, sensors, rendering |
| C — Protohackers / CTools | ~6 h | ~3 h | Fundamentals, with a grader |
| C++ — vehicle "brain" | ~5 h | ~9 h | Estimation, control, codecs (primary language) |
| Buffer | ~2 h | ~2 h | Overruns, bad days, rest |

---

## Rules of the road

- **15-minute minimum.** On a low day, the only commitment is opening the project for 15 minutes.
- **End every session with a next-step line** in the Session Log. Next session starts by reading it — no decisions needed to begin.
- **Timebox, then ship "good enough."** When a timebox runs out, write down what's left and move on.
- **Build what the current problem needs.** Generalize the second time you need something.
- **New ideas go in the Parking Lot**, not into this week.

### Low-energy menu (pick one, it counts)
- [ ] Write one unit test for something that already works
- [ ] Run the profiler and just *read* the output
- [ ] Re-read a Protohackers spec and list its edge cases
- [ ] Read one short article on a concept from this plan (EKF, pure pursuit, arenas, reflection)
- [ ] Clean up / document one function

---

## Week 1 — Dec 7–13: foundations

### Rust — Siezed → `sim-core`
**Milestone: drive a box around a ground plane with the keyboard.**

- [ ] **Confirm the build mode.** Run with `cargo run --release` and note frame time on the ~1000-poly model.
- [ ] **Profile.** Add to `Cargo.toml`:
  ```toml
  [profile.release]
  debug = true
  ```
  Then `samply record ./target/release/<bin>` (or `perf record` → Hotspot). Save a screenshot as the *before*.
- [ ] **Fix the top hotspot** (likely: rasterizing over the full frame instead of the triangle's bounding box). Record the *after*.
- [ ] *(Optional, ≤1 h)* Swap model loading to `tobj`; render each material's `Kd` as a flat color.
- [ ] **Roadmap §4:** `App` trait with `update(dt)` / `render(&mut RasterTarget)`, `InputState` per frame, frame timing (dt, FPS).
- [ ] **Create the `sim-core` crate** (no rendering dependencies):
  - [ ] Fixed-timestep accumulator (physics at fixed `dt`, e.g. 100 Hz; render runs at whatever rate it gets)
  - [ ] Kinematic bicycle model (see Reference)
  - [ ] Vehicle state struct: position, heading, speed, steer angle
- [ ] **Hook it up:** keyboard → steer/throttle → `sim-core` → Siezed draws a box on a ground plane, chase camera optional.

### C — Protohackers Prime Time
**Milestone: Prime Time passes the grader.**

- [ ] **Hash map fixes (timebox 2 h)** — not needed for Prime Time, so cap it:
  - [ ] Key comparison: compare stored key sizes too, or require `cmp` when `key_ops.size` is set
  - [ ] Add `free` hooks to `key_ops` / `value_ops`; call them in `erase` and `free`
  - [ ] Check `node->hash == hash` before calling `cmp`; hash once per insert
  - [ ] `set_key_ops`: refuse (or rehash) when `length > 0`
- [ ] **Arena allocator** (chained blocks — never `realloc` a block) + tests:
  - [ ] `arena_alloc(a, n, align)`, `arena_free(a)`
  - [ ] *(Nice)* `arena_reset(a)` that keeps the first block for reuse per connection
- [ ] **Line framing:** growable receive buffer → find `\n` → handle line → `memmove` remainder. Enforce a max line length; over it = malformed + disconnect.
- [ ] **JSON value type** (tagged union; objects as parallel arrays of keys/values, linear search).
- [ ] **Recursive-descent parser:** `parse_value` dispatches on first char → null / true / false / number / string / array / object.
  - [ ] Whitespace handling, trailing-garbage check
  - [ ] Numbers: keep raw text; decide integer vs non-integer from it
  - [ ] Strings: view into input when no escapes; decode into arena when there are (`\" \\ \/ \b \f \n \r \t`, `\uXXXX` → UTF-8, surrogate pairs)
- [ ] **Prime Time logic:** validate request shape exactly per spec, primality test, encode response, malformed → respond + disconnect.
- [ ] Run against the grader. List every failure case here as you hit it:
  - …

### C++ — setup and spec
**Milestone: reflection compiles, and the sim spec exists.**

- [ ] **Install GCC 16** and verify reflection with a hello-world:
  ```bash
  g++-16 -std=c++26 -freflection hello_reflect.cpp -o hello && ./hello
  ```
- [ ] **New repo for the vehicle brain.** CMake, tests (Catch2 or doctest — or your own tiny harness), warnings on (`-Wall -Wextra -Wpedantic`).
- [ ] **Fill in the Sim Spec below** — one page, v1 only.
- [ ] **Define `SensorFrame` and `Command` structs** in a header that matches the spec.

### Week 1 review (Sunday Dec 13)
- [ ] What got done? What slipped, and why?
- [ ] Anything to cut from Week 2?
- [ ] Profiling before/after numbers: ______ → ______

---

## Week 2 — Dec 14–20: close the loop

### Rust — lockstep sim server
**Milestone: `sim-core` runs headless and serves sensor frames over UDP.**

- [ ] **Headless binary** for `sim-core` (no window) — runs faster than real time.
- [ ] **Wire format** per the spec: little-endian, no padding, declaration order. Hand-write encode/decode with `to_le_bytes` / `from_le_bytes`.
- [ ] **Golden test vectors:** write 2–3 known `SensorFrame` / `Command` values to `test_vectors/*.bin` (or hex). Both Rust and C++ tests check against them.
- [ ] **Lockstep loop:** send `SensorFrame{tick N}` → wait for `Command{tick N}` (with timeout + resend) → step physics → N+1.
- [ ] **Sensors v1: ideal** (true values). Noise/bias come later.
- [ ] **Siezed renders the sim** — draw vehicle + waypoints; this can be a viewer of the headless sim's state.

### C++ — the brain, v1
**Milestone: C++ follows waypoints in the Rust sim. 🎯**

- [ ] **Reflection codec:** `encode<T>` / `decode<T>` for any aggregate of arithmetic types, C arrays, and nested aggregates. Sketch — verify names against GCC 16 docs:
  ```cpp
  template <typename T>
  void encode(const T& v, Writer& w) {
      if constexpr (std::is_arithmetic_v<T>) {
          w.put_le(v);
      } else if constexpr (std::is_array_v<T>) {
          for (const auto& e : v) encode(e, w);
      } else {
          constexpr auto ctx = std::meta::access_context::unchecked();
          template for (constexpr auto m :
                        std::define_static_array(std::meta::nonstatic_data_members_of(^^T, ctx)))
              encode(v.[:m:], w);
      }
  }
  ```
- [ ] **Round-trip tests** + pass the shared golden vectors.
- [ ] **`Platform` concept** + `SilPlatform` (UDP, blocking `read_sensors()`, `write(Command)`).
- [ ] **Controller:** `Command step(const SensorFrame&)` — pure, no I/O.
  - [ ] v0: drive a circle (constant steer) — proves the loop works
  - [ ] v1: pure pursuit to a waypoint list (see Reference)
- [ ] **`run(platform, controller)` loop** and a CSV log of state + commands per tick.
- [ ] **Stretch:** `Mat<R, C>` with compile-time dimensions, or strong types for frames (`Vec3<World>` vs `Vec3<Body>`).

### C — light week
- [ ] Read the **Means to an End** spec; list edge cases.
- [ ] *(If energy)* Binary message framing (fixed 9-byte messages) + per-session storage.

### Week 2 review (Sunday Dec 20)
- [ ] Did the loop close? Screenshot / clip it.
- [ ] What's the next two-week block? Candidates: sensor noise + EKF, a second vehicle (quad / fixed-wing), Means to an End, texturing, STM32 dev board as hardware-in-the-loop.

---

## Sim Spec v1 (fill in during Week 1)

**Vehicle:** car, kinematic bicycle model. Wheelbase `L` = ____ m. Max steer = ____ °. Max accel = ____ m/s².

**Conventions** *(decide once, write it here, never guess again)*
- Units: SI everywhere (m, s, rad)
- World frame: ENU / NED → **____**
- Body frame: x forward, y ____, z ____
- Heading: 0 = ____, positive = ____

**Messages** (little-endian, no padding, field order = declaration order)

| Message | Fields | Bytes |
|---|---|---|
| `SensorFrame` | `u32 tick`, `f32 accel[3]`, `f32 gyro[3]`, `f32 wheel_speed`, `f32 pos[2]` (ideal GPS), `f32 heading` | ____ |
| `Command` | `u32 tick`, `f32 steer`, `f32 throttle` | ____ |

**Timing:** physics `dt` = ____ s (e.g. 0.01). Sim owns time. Lockstep: one `SensorFrame` → one `Command` per tick.

**Transport:** UDP. Sim on port ____, controller on port ____. Timeout ____ ms → resend `SensorFrame`.

**v1 success criteria:** vehicle visits all waypoints in order, cross-track error < ____ m.

**Explicitly out of scope for v1:** sensor noise, estimation, dynamics beyond kinematic, real hardware, RTOS.

---

## Reference

**Kinematic bicycle model** (rear-axle reference, steer δ, wheelbase L):
```
x' = v cos ψ
y' = v sin ψ
ψ' = (v / L) tan δ
v' = a
```

**Pure pursuit:** pick a lookahead point at distance `Ld` along the path; α = angle from vehicle heading to that point.
```
δ = atan( 2 L sin α / Ld )
```
Start with `Ld` ≈ 2–3 × wheelbase; scaling `Ld` with speed helps.

**Fixed timestep:**
```
accumulator += frame_dt
while accumulator >= dt { step(dt); accumulator -= dt; }
render(interpolate(prev, curr, accumulator / dt))   // interpolation optional
```

**Tools:** `samply`, `perf` + Hotspot, `cargo flamegraph`, `tracing` + `tracing-tracy`, `tobj`, `image`, GCC 16 (`-std=c++26 -freflection`).

---

## Session Log

| Date | Track | Time | Done | Next step |
|---|---|---|---|---|
| | | | | |

---

## Parking Lot
*(Ideas that would derail this block — park them here)*
- MTL textures + perspective-correct UVs
- wgpu port
- Quadcopter / fixed-wing dynamics (Beard & McLain)
- EKF + sensor noise models
- STM32 hardware-in-the-loop
- RC car PCB
- RTOS (FreeRTOS POSIX port / Zephyr `native_sim`)
