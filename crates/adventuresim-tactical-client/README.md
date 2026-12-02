# Fabelgeist tactical client

[Immutable scene preparation](generation.md) describes shared worker products,
readiness, residency and typed preparation failures.

[Regional environment presentation](regional-map.md) describes the retained
geographic camera, terrain surface and browser command boundary.

The atmosphere extraction backport is required by the selected Bevy 0.19 engine.
The build script reads the resolved version from the workspace lockfile and
requires removing that backport and its guard when the project selects Bevy 0.20
or later. Releasing a new upstream engine does not change the selected engine or
make an otherwise unchanged build fail. This check does not access the network.

## Runtime equipment fitting

Armor and clothing are generated locally from each wearer's evaluated, unposed
body. Identity and skeletal fit morphs are evaluated on the body once; skeletal
proportion offsets then place its vertices and fitting landmarks. Equipment
contains no body-shape morph targets. Its inverse bind poses belong to that
wearer's rest skeleton, so animation does not apply proportion changes twice.

The client queues fitting outside frame updates on native builds and awaits
WebGPU initialization and readback in the browser. The compute device creates
no canvas; Bevy renders the resulting geometry in the existing game canvas.
Offline exporters retain their reusable morph-equipped asset workflow.
Compute and rendering dependencies must use the same `wgpu` release: linking
two releases into the browser client duplicates their vendored WebGPU bindings.

Strategic loading fits the equipment actually requested by the scene. The device
and compiled compute kernels stay alive across city travel; loading does not fit
and discard the entire authored catalog first. Strategic scene readiness waits
for its requested fits, and preparation failures surface as loading errors.
Newly encountered wearers receive their own fitted meshes.

Fits are cached by item design, anatomical placement, and evaluated body shape.
The last 128 variants remain available across travel; live entities retain their
own mesh handles after cache eviction. Changing wearer or proportions requests a
new fit. Holding or dropping a previously fitted item preserves its shape and
anatomical placement across placeholder rebuilds. Carried and dropped meshes
are centered rigid objects; only worn equipment binds to the wearer's skeleton.

Measure fitting separately from rendering with the real canonical body:

```powershell
cargo run -p adventuresim-tactical-client --example runtime_equipment_bench -- assets/animations/biped/unarmed/base.glb 3
```

The JSON records separate device opening, first use, and repeated fits. The
vambrace and breastplate comparisons use the same batched readback for one body
and the full set of body morph endpoints; they isolate morph generation cost.
The browser probe example exercises the same asynchronous runtime generator.
Build it with `cargo build -p adventuresim-tactical-client --example
armor_browser_probe --target wasm32-unknown-unknown --no-default-features`.
Run the matching `wasm-bindgen` CLI with `--target web` into an output directory,
copy `examples/armor_browser_probe.html` there as `index.html`, and copy
`assets/animations/biped/unarmed/base.glb` from the repository as `body.glb`.
Serve that directory on localhost. The page reports initial preparation time,
geometry validity, and first and repeated fitting times for twelve equipment
types after preparation. Kernel counts identify any missed first-use work.
Gorget and mail-coif section measurements intersect body triangles, so fitting
does not require dense vertices near each anatomical measurement plane.

`animation-viewer --armor-harness wearer-fit` renders a gorget, cuirass, and
paired vambraces on the actual animated wearer for fitting inspection.
Device builders generate pauldrons, wrapped tassets, anime breastplates, and
puff-and-slash clothing as well. Unsupported recipes fail readiness instead of
loading served equipment meshes or silently substituting another design.

Generated equipment uses ordinary skeletal attachment during animation. Metal
parts retain their authored rigid joint ownership; cuirass courses share one
chest attachment, and pauldron distal lames follow the upper arm. There is no
runtime plate solver, body collision mesh, or per-frame contact search in this
generation path. Generation-time layer fitting and closed-shell validation do
not establish collision-free animation. Independent plate articulation and
contact correction are separate work.

## Tactical loading screen

Spawning a tactical client, on native startup or browser `enter-tactical`,
starts a load. An opaque overlay with one progress bar per stage covers the
scene while it builds behind it, because render pipelines only compile for
what is actually drawn. Player input, cursor capture and the equipment slot HUD
stay held until the reveal. The browser page draws the overlay (see
[the HUD](#the-hud-is-dom)). A native client without the
[`native-hud` feature](#desktop-hud-native-hud) has no HUD, so there the gate
holds gameplay without showing anything and a failure is only logged.

The stages are connection, joining the scene, textures, terrain, distant
landscape, trees, ground cover, sky, equipment, the local character's pose and
shaders. Each reads the marker left by the system doing that work. Trees and
shaders have no known total, so their largest observed backlog stands in for
one. Tree, vista and ground-cover generation run inside a single frame, so
those bars jump from empty to full while that frame blocks.

When every stage has been finished for four consecutive frames the overlay
fades out over 0.6 seconds. A load fails if the connection ends, a required
asset cannot be loaded, or no stage changes for 90 seconds of game time, which
stops while a browser tab is in the background. The equipment stage finishes
once generation has fitted or failed everything characters carry, so an item
that cannot be generated is logged and left out rather than ending the load.
Failure shows the reason with Retry, which the page sends back as the
`retry-tactical-load` browser command and which spawns a new client for the
same server and character, and Exit, which calls the host page's
`window.exitTactical()`.

Pipelines first used after the reveal, such as those for objects outside the
initial view, can still compile during play. Headless clients run without the
screen, so automation controls input from the first frame.

## The HUD is DOM

Apart from the desktop HUD below, the client links no Bevy UI, text or
stylesheet crates. Its HUD is HTML, CSS
and SVG in the browser page: `tactical-hud.js` and `tactical-hud.css` in
`crates/adventuresim-stdb-module/static/`, which both `tactical.html` and the
strategic page's persistent renderer install over the game canvas before the
client boots.

`src/hud.rs` is the bridge. On wasm each of its functions is one
`#[wasm_bindgen]` call into a `window.hud_*` function; the systems in
`src/ui.rs`, `src/ui/wheel.rs`, `src/equipment/slot_hud.rs` and
`src/loading_screen/view.rs` compute what the HUD shows and push it only when
it changed, so an idle frame crosses nothing into JavaScript. Structured views
cross as JSON. An enemy's incapacitation wheel is the exception that moves
every frame: its shape crosses as JSON only when an arc changes, and its
position crosses alone as numbers, which the page applies as a CSS transform
without rebuilding, restyling or laying out the wheel. Clicks on the slot HUD
and the loading screen's Retry return as browser commands (`press-slot-hud`,
`retry-tactical-load`).

The HUD shows the incapacitation wheels, the aim reticle, the weapon guard, the
attack timer and result, limb condition, the controls line, the tactical
outcome banner, the equipment slot grid and the loading screen. Debug readouts
(position, frame rate, connection, the player list and the F6 to F8 states) are
gone; F6, F7 and F8 log their state instead. The native client has no HUD
unless built with [`native-hud`](#desktop-hud-native-hud).

### Desktop HUD (`native-hud`)

The `native-hud` feature shows the same HUD in the desktop client. It runs the
page in an offscreen Chromium through the Chromium Embedded Framework (CEF,
via `bevy_cef`) and draws it over the game as a transparent full-window
`bevy_ui` node; pointer events on fully transparent pixels reach the game.
`src/native_hud.rs` serves `native-hud.html`, `tactical-hud.js`,
`tactical-hud.css` and their assets from
`crates/adventuresim-stdb-module/static/` through a `hud://` scheme, so it is a
development-only build. `src/hud.rs` queues each `window.hud_*` call and sends
the frame's calls to the page as one host event once the page reports it is
ready; Retry and slot HUD clicks come back as the same events the browser
runtime raises.

CEF is not part of the repository. Install the build matching `bevy_cef`
once, then build with the feature from the dev shell, which puts
`libcef.so` on the library path:

```sh
cargo install export-cef-dir@152.3.0+152.0.6 --locked
export-cef-dir --force ~/.local/share/cef   # about 1.5 GB unpacked
TACTICAL_CLIENT_FEATURES=native-hud just tactical-play combat
```

`TACTICAL_CLIENT_FEATURES` adds comma-separated client features to the
launcher's client build. Without `CEF_PATH` (set by the dev shell), the
`cef-dll-sys` build downloads Chromium itself, which is why CI lints the
client without this feature.

The browser build (`just build-wasm`) leaves out the `debug` feature. With
`debug`, `bevy_remote` links `bevy_dev_tools`, which links `bevy_ui` and
`bevy_text`; no UI plugin runs. Only the animation viewer draws Bevy text, its
capture labels, through the `capture-label` feature.

## Sound

Gameplay systems decide what plays, where, how loud and at what speed, and
`src/sound_output.rs` hands that to the platform. The browser client plays
through Web Audio: `crates/adventuresim-stdb-module/static/sfx.js` defines the
`window.sfx*` functions the client calls. The browser decodes each file once
with its own decoder, and one AudioWorklet mixer (`sfx_worklet.js`) plays every
voice on the audio thread. No decoding or mixing runs on the frame loop, and a
sound creates no Web Audio nodes. Any page that runs the client must load
`/tactical/sfx.js` as a classic script before the client module starts.
`tactical.html` and the strategic shell both do.

Native builds are silent. They serve development and profiling, and the wasm
build carries no Bevy audio, rodio, lewton or cpal.

One-shots are spatial. Their channels are summed to one and sent to each ear
with Bevy audio's former spatial law: inverse-square falloff from a fixed pair
of ears 4 m apart at the world origin. The client never placed a listener, so
that default is what it has always used. Wind and the rain beds are endless
stereo loops at a volume set every frame. A loop's file loads the first time
it is asked to be heard. One-shots are preloaded at startup and dropped, not
queued, until the browser's audio is unlocked by a click or key press.

## Missiles

The server resolves a ranged shot at once and sends every client
`MissileLoosed`: where the missile left the bow, where it ended, and the
character it lodged in, if any. Every shot at a character is aimed at the
chosen body part and thrown off that aim by a random angle
(`realtime_authority.ranged.aim_spread_degrees` in
`content/tactical/combat.yaml`, widening toward
`incapacitated_aim_spread_degrees` as the shooter's incapacitation grows). It
wounds the first body-part hitbox its line enters, so long shots miss more
often and a shot tipped low can wound a lower part. A wounding arrow ends in
the body, one stopped by a shield or weapon ends where it met them, and a
miss or a dodged arrow is shown flying past. `src/missiles.rs` draws an arrow
along that flight. It travels at bow speed (45 m/s), launched just high
enough that gravity brings it down on the end point, and turns to follow its
path. An arrow that lodges in a character sticks, tip first, in the bone of
its skeleton nearest the struck point, as a child of that bone, so it stays
in the body when the character turns, falls or lies down. Any other arrow
disappears at the end of its flight. The arc is only presentation: the
server's line-of-sight check uses a straight line, and the wound lands when
the shot resolves, a fraction of a second before the arrow arrives.

## Browser release builds

`just build-wasm` keeps the gameplay client on the workspace `release` profile,
without the `debug` feature, and builds the art demo separately with the
size-oriented `wasm-release` profile and no default features. The demo therefore
excludes debug tooling without removing it from ordinary client builds. The
build requires the exact `wasm-bindgen` version in `Cargo.lock` and the Binaryen
version pinned in the root `package-lock.json`; run `npm ci` to install the
latter.

The build applies `wasm-opt -Oz` only to the art demo after `wasm-bindgen` and
writes raw, gzip level 6, and Brotli level 11 sizes to
`crates/adventuresim-stdb-module/static/wasm/bundle-sizes.json`. In the browser,
the developer console's `[art-demo startup]` record separates module download
from Wasm compilation and initialization, making a cold-cache startup directly
repeatable in browser developer tools.

Outdoor PBR lighting uses Bevy's live atmosphere for sunlight transmission,
horizon occlusion, the solar disc and aerial perspective. Generated sky
radiance supplies diffuse and specular environment lighting at intensity one;
there is no added global ambient visibility floor. The environment map is
cached only after GPU completion and invalidated by scene, weather, time,
selected atmosphere, its position/scale, or scattering-medium changes. Camera
exposure does not invalidate unexposed sky radiance. Probe retirement runs
after Bevy's deferred preparation commands. The live atmosphere remains enabled
after the environment bake.

The pinned Bevy 0.19.1 atmosphere shaders use local, source-attributed
corrections: generation samples texel centres, and the forward/inverse lookup
coordinate maps agree. Canonical shader handles and imports stay intact, so
visible sky and environment baking use the same mapping. A shader reload
invalidates the bake; capture readiness waits for the corrected GPU pipelines.
The analytic planet ground samples sunlight transmission at its surface
radius, retaining the dependence on solar angle.
With multisample anti-aliasing, atmospheric scattering and transmission use
each sample's depth and viewport position, so mixed terrain/sky pixels receive
the corresponding transport before color resolution.

This environment map samples the atmospheric medium; the separate animated
cloud renderer is not included in it. Cloud radiance, cloud beam transmission,
and scene bounce lighting require further transport integration. The existing
weather source attenuation is an approximation, not a full cloud-scattering
solution.

The tactical client renders transient server-authoritative combat state with
Bevy. Skeletal animation is presentation-only: the server replicates compact
`SkeletonState` posture, locomotion, stance, action, and timing coordinates;
the client selects and blends authored poses, then applies procedural look and
terrain leg IK.

The equipment HUD shows procedural weapons, holders, and armor as color
portraits on black squares. Weapon recipes render once per design and cross to
the page as RGBA; armor shows the baked portrait for its manifest placement.
See the [portrait workflow](../adventuresim-weapon-model/README.md#equipment-portraits)
for lighting and regeneration commands.

The page draws the centered incapacitation wheel in SVG without taking pointer
input. The segmented arc surrounds the crosshair, starts at 12 o'clock, and
uses the strategic condition colors for live pain and blood loss plus enrolled
fear, fatigue, hunger, thirst, and temperature; tactical imbalance is white.
Zero incapacitation draws nothing and a full revolution is the visible maximum.

The gameplay camera is likewise client presentation. A single retained rig
blends from centered lowered-guard exploration to raised-guard right-shoulder
aiming without smoothing manual yaw or pitch. Focus translation uses bounded
anisotropic critical damping and a screen-space sweet spot sized to the current
boom distance. A box enclosing the eye and near-plane corners sweeps from the
controller center around hard geometry. The final framed position is swept
again, so shoulder offsets and focus lag cannot bypass the collision check.
Tight spaces blend toward a close shoulder view with a small height offset and
reduced focus lag. Collision and close framing are resolved together before
recovery, including corners where the close view meets a second obstacle.
Retraction is immediate; recovery waits briefly and then uses critical damping
and distance hysteresis. Soft occluders remain excluded from camera collision.
Raised aiming resolves the center-screen camera target and the subsequent
muzzle path separately. Debug builds use `F6` to show rig, collision, smoothing,
occlusion classification, and aim-ray telemetry.

Camera frame intervals are capped at 0.1 seconds. Collision hold time is a
finite nonnegative interval, including zero, with the existing 0.12-second
default. Horizontal and vertical follow, mode-transition and collision-recovery
coefficients are finite signed shaping seconds. Profile interpolation precedes
the damping equation's existing response floor, so finite zero and negative
coefficients retain their behavior. Invalid authored temporal values fail
checked admission. Blend and profile results are prepared before replacing
their retained filter values; this does not make all camera updates atomic.

The tactical workspace targets Bevy 0.19, Avian 0.7, Ahoy 0.2, Replicon
0.41, Aeronet 0.21, and Enhanced Input 0.26. The engine upgrade does
not move animation or movement authority: `SkeletonState` and controller state
remain server-owned, while authored pose evaluation, lighting, and the Bevy
world-asset scene attachment are client presentation. Native and Wasm builds
share those semantics through their existing explicit feature sets.

## Client-generated geological geometry

Collider-bearing rocks replicate compact recipes containing a seed, silhouette
archetype, lithology, dimensions, and conservative collision radius. The
tactical server creates only the bounded sphere collider and transform. The
client samples each recipe on a small uniform grid and extracts its render
surface with the private Surface Nets implementation in
`src/presentation/volumetric.rs`; it rejects non-finite fields and tests the
result for deterministic, outward, closed topology. Loose-stone ground cover
reuses four shared client-generated variants without collision or foliage wind.

This extractor is infrastructure for later bounded cliffs, overhangs, and cave
patches, not an implemented cave system. Future scene authority must send a
compact deterministic field recipe, never a server-generated render mesh.
Authored clips are sampled by the client-owned pose buffer. The semantic router
reads presentation state, resolves weighted clip samples through the animation
pack catalog, and applies fixed-rate FK with per-joint inertialization before
procedural terrain, body-response, and weapon-constraint passes. The validated
server configuration owns each sampling rate and its positive reciprocal.
Buffered sample counts are distinct from elapsed seconds and absolute ticks;
checked interval arithmetic precedes replacement of buffered poses. Inertial
clocks retain checked elapsed time while their polynomial kernels keep the
existing numerical stencil and denominator floors.
Pose buffers distinguish inactive state from retained authored display history.
The first plan snaps to its target; later transitions capture displayed output.
Visibility and physics ownership remain separate: pinning a physics pose does
not establish authored display history. Ordinary locomotion adopts its first
vertical hip correction even at zero elapsed time, then retains that correction
on subsequent zero-elapsed observations.

Shared semantic evaluation and resolved playback carry the same core
`BlendWeight`, `CyclePhase` and `ClipMirror` owners. Weights admit every finite
nonnegative contribution, including values above one; checked accumulation
rejects overflow. Cycles remain finite, signed and unwrapped until a periodic
operation. Mirroring remains binary and serializes as a Boolean. Declared span
endpoints remain in the playback plan even at zero weight; numerical sampling
skips zero contributions. Continuation coordinates and their tangent operations
remain distinct from cyclic phase.

`ClipDuration` admits finite nonnegative seconds, while `ClipTime` admits signed
finite sample positions. Baked clips and both span families retain checked times
and weights until native interpolation or Bevy sampling. Pose interpolation
carries a checked fraction of the fixed sample interval.

The deterministic override stores an `AnimationSampleTick` with the shared
`AnimationElapsed` interval. Repeated observations retain zero elapsed time.
Body response carries finite signed angles, angular velocities and body-local
velocity/acceleration; checked norms and arithmetic remain necessary after
component admission. Failed arithmetic leaves the previous response intact.
Retained run amplitude, authored compensation and landing compression use
nonnegative metre distances; absorption/recovery use nonnegative metre-per-second
rates. Displayed waves and transition offsets use the existing signed metre
owner. Height updates commit only after their checked operations succeed.

Combat YAML owns the observation cap, calibration grid and accepted foot range,
landing tolerances, body-response caps/reference accelerations and safe-settle
interval. Playback drift measurement blending admits only fractions in `[0, 1]`.
Cadence retains checked nonnegative step distances and stance-slip budgets;
selected-axis calibration positions retain signed metres. A fitted phase curve
owns its periodic sample grid and checked seam; an empty or singleton mapping
is explicitly identity, while missing calibration remains absent. Each motion
prepares its fit before replacing its cache entry. Malformed arithmetic is
rejected without marking the clip measured; a valid but unrepresentable fit is
marked observed and uses the simulation profile until its source is invalidated.
Calibration use also checks the relevant runtime tuning and current immutable
rig/retarget offsets before selection. A mismatch excludes that stale entry
until the existing post-sampling calibration pass prepares its replacement;
actor observations, gameplay clocks and unrelated history are retained.
Capture plans and required cadence acceptance propagate distance failures before
publishing their owned plan/report; inspection JSON is prepared separately and
published only after the selected plan succeeds.
The visual root offset uses the existing signed metre owner. Capture frames
retain scenario classification for terrain policy; text is decoded once at
source admission and projected back to labels for authored lookup or reports.

Motion filename stems and asset directories pass checked catalogue admission.
Built-in motions and skeleton families use authored associated constants, while
valid custom identities remain open. A playback plan is admitted after all grip
contributions join; even zero-weight endpoints retain their declared topology.
Clip/source revisions invalidate availability, baked poses, per-character and
shared cadence measurements, phase curves and retained plan keys before new
sampling. Invalid replacement durations remain unavailable until a valid asset
revision arrives. Completed optional requests retain their admitted path even
when no typed handle was returned, so a later managed glTF revision can recover
the same motion by its full asset source, path and label. A failed source or
child clip cannot republish an older asset value as available. This association
does not create a per-frame file retry or a watcher for unrequested assets.
Native asset-store changes invalidate asset-derived pose, stride, phase and
cadence caches before either evaluation or presentation. This conservatively
rebuilds unaffected entries too; native event flushing can cause one additional
rebuild after a real change, while stable frames retain their caches. Actor
observation history and animation clocks are unchanged.

Height amplitudes and speeds share zero-permitting finite measurement leaves.
Body angles retain their signed response-frame role; angular caps use a finite
nonnegative magnitude. Dive, braking and interpolation retain separate roles
over a shared finite unit interval, with each producer keeping its clamp or
rejection policy. Body-response smoothing requires positive seconds; zero now
fails configuration admission before the spring's division. The bake-grid and
phase-fit floors retain their previous values in combat YAML.

Absolute observations use `AnimationSampleTick`; durations use
`AnimationSampleSpan`. Capture increments still wrap, while existing saturated
action/posture deadlines retain their endpoint behavior. Review scenarios carry
admitted execution and acceptance policy through analysis. Captured bones retain
`BoneRole`, and analysis preserves the former lexical report-label order for
floating folds and first-worst ties. Labels and scalar values project at JSON,
HTML, seed and native numerical boundaries. Rejected capture observations write
a failure artifact and terminate instead of retrying the same frame forever.

## Animation export contract

The humanoid base rig is independent from authored motions:

```text
assets/animations/biped/unarmed/base.glb
assets/animations/biped/unarmed/walk.glb
assets/animations/biped/unarmed/swing.glb
assets/animations/biped/unarmed/thrust.glb
assets/animations/biped/unarmed/offhand.glb
```

Only `base.glb` supplies a spawnable scene. Its default scene must retain the
skinned character mesh; `prepare_rig_base.py` strips only authoring helpers such
as the placeholder weapon cylinder. The client attaches this authored scene to
both the client-controlled character and replicated remote characters. Each
other file contains exactly one coherent motion, named or unnamed, and never
has its scene attached. The
30fps `AnimationPackCatalog` explicitly owns every semantic pose through a
file/frame anchor and includes unnamed endpoint/closure frames. Source motion
files belong under `assets_src/biped/unarmed/`; `assets_src/base.*` remains the
rig-source special case until `assets_src/biped/unarmed/base.casc` has a
matching
base GLB export.

Publish and verify every currently available runtime animation without changing
source exports:

```powershell
python scripts/prepare_rig_base.py assets_src/biped/unarmed/base.glb assets/animations/biped/unarmed/base.glb
python scripts/prepare_animation_assets.py
python scripts/prepare_animation_assets.py --check
```

Motion publication validates the one-animation, duration, and canonical
bone-path contracts. Runtime motion GLBs preserve only the canonical hierarchy,
bind transforms, and animation data; mesh, skin, material, texture, and image
payloads remain solely in the spawnable runtime `base.glb`. The publisher keeps
only catalog-addressable frames for ordinary motions, removes tracks that equal
the bind transform, and collapses other constant tracks to one key. Walk and run
store five cubic anchor keys rather than Cascadeur's exported in-betweens.
The `.casc` projects are tracked authoring sources. Their reproducible
`assets_src/**/*.glb` exports are ignored; export them locally before publishing
the tracked runtime GLBs.

Use these conventions:

- glTF coordinates and meters: +Y up, -Z forward, +X anatomical left;
- the scene root stays at the origin and gameplay movement is not baked into it;
- the armature bind pose is a T-pose, which is the final runtime fallback;
- each motion GLB contains exactly one animation and preserves its documented
  semantic anchors;
- locomotion uses only its contact and passing/flight anchor frames. The
  runtime constructs contact -> passing -> mirrored contact -> mirrored
  passing -> contact by sampling the two exact catalog frames on distinct Bevy
  graph nodes, selecting pre-mirrored endpoint clips, and blending complete
  poses with linear quarter-cycle weights;
  every exported in-between key and every later exporter key is ignored; and
- packs in one fallback chain use identical bone names and hierarchy.

Lower-body reflection is evaluated in character space so anatomical left and
right retain their lateral spacing while exchanging gait roles. Authored
upper-body carriage remains intact; explicit hand targets and weapon
constraints apply only when gameplay supplies them. Root, pelvis, spine, neck,
and head translations are clamped around the authored bind pose before look
and final IK, while authored joint rotations remain intact. During active
locomotion, sparse anchor blending advances linearly with phase so the pose
cannot ease to a hold and then accelerate between anchors. Gait parity is
binary per endpoint and is applied before blending; the runtime never
fractionally reflects an already blended skeleton, which would collapse the
forward/back separation of bilateral limbs.
Authored root/pelvis Y is normalized, then the
shared gait profile supplies grounded bounce or a gravity-shaped run flight
arc with two phase-aligned peaks per cycle without moving the gameplay
controller. A contact-edge calibration translates the complete visual rig so
the supported sole meets the rig floor, then retains that baseline through the
stride without reconstructing either leg. Idle poses blend back
to their authored central-bone transforms. The 33mm hierarchy compensation is
measured for upright, lowered-guard `humanoid_unarmed` locomotion only; guard
movement and specialized packs receive no inferred compensation.

## Deterministic animation capture

Republish after changing any motion with
`python scripts/prepare_animation_assets.py`; CI-style verification uses the
same command with `--check`. The publisher requires Python 3 and NumPy.

The native `animation-viewer` binary is a deterministic gameplay-presentation
fixture rather than a separate pose renderer. It installs the gameplay player,
camera, scene presentation, authored FK, pre-mirrored gait endpoints, whole-body
fallback mirroring, look, and terrain-IK plugins, then advances the shared
authoritative locomotion projector at its real 64Hz fixed tick. Default-off
scenarios retain authored ordinary leg motion with a vertically fixed gameplay
root; the explicit cross-slope scenario opts into the seeded terrain-IK pass.
Coverage includes two-cycle 2.0m/s walk, 3.75m/s blend, 5.5m/s run, raised-guard
full/half-speed movement, and start/stop, guard-entry, and guard-release
transitions. Every logical tick is captured first from the raw gameplay
third-person camera, then from side and front diagnostic cameras with a skeleton
overlay and yellow supported-foot / pink swing-foot markers. The simulation is
frozen while those three views are rendered, so they describe one pose. The
output includes per-view PNG sequences, `manifest.json` bone and support
telemetry, and an `index.html` normal/half/quarter-speed reviewer with
representative contact sheets. A missing rig or unresolved locomotion clip times
out with `failure.txt` rather than hanging.

Run it from the repository root:

```powershell
cargo run -p adventuresim-tactical-client --features capture-label --bin animation-viewer -- --output target/animation-captures/locomotion-review
```

Use `--armor-harness close-helmet` to generate the close helmet through
normal gameplay equipment loading. Capture waits for fitted geometry,
materials, wearer skin bindings, and the absence of equipment morph targets.
Front and side views follow the head at inspection distance; the
gameplay view keeps its usual framing. `armor-readiness.json` records the
resolved parts and weights. `--scenario ordinary-camera-pitch` exercises
lowered-guard idle and head pitch; `--scenario raised-guard-stationary-turn`
exercises guard and turning. Add `--hidden` for automated captures without a
visible desktop window.

For supplementary boundary inspection, use `--camera-orbit-degrees 120` to
rotate the front and side cameras around their existing focus. Gameplay framing
stays unchanged. `--diffuse-armor` removes metallic highlights and makes the
supporting cuirass translucent while keeping body anatomy visible. The capture
records these options in `inspection.json`; neither option changes fitting.

Use `--armor-harness puffed` for paired puff-and-slash sleeves and hose. Their
ring and panel geometry, anatomical section fitting, shell extrusion, and skin
correspondence run on the client GPU. Component materials retain the authored
outer fabric and undercloth colors. Worn parts share the evaluated wearer rig;
carried or dropped material parts retain one common item origin.

Use `--asset-root` when invoking it outside the repository root,
`--scenario steady-walk-2.0` for a focused iteration, and
`--frames-per-sample` to change the render settle interval (not the simulated
64Hz sample interval). Open `index.html` after capture and review each scenario
at normal speed before using slow motion. The manifest tracks pelvis, chest,
head, shoulders, elbows, hands, hips, knees, and feet; finite transforms; loop
seams; per-frame displacement and rotation spikes; knee direction;
terrain-relative foot clearance/support/slip; contact-sole grounding;
controller-height stability;
phase-indexed contact/pass height; visual peak count; run flight duration and
sole clearance; and pelvis/head stability. These
values are regression signals and do not establish biomechanical correctness
without visual review.
Capture fails for teleport-scale continuity, ground penetration, duplicate
front/side/third-person image output, missing artifacts, or excessive
supported-foot per-frame slip and planted-interval drift, and records the
responsible frames.

The fixture synthesizes deterministic controller observations at the shared
server projection boundary; it does not run the transport or physics character
controller. Only the cross-slope probe follows rendered
terrain height; flat scenarios verify that animation never changes controller Y.

## Real-client animation diagnostics

Use the supervised diagnostic profile when a problem appears in gameplay but
not in `animation-viewer`:

```powershell
just tactical-play diagnostic
```

This launches the ordinary native client, server, transport, replicated
physics controller, and rendering stack. Once the controlled character is
available, the client turns 90 degrees right, holds forward at 0.5 analogue
input for two seconds, raises its guard for half a second, starts a real
preferred attack, captures a PNG during the attack, exercises full-speed
movement and posture transitions, stops, and exits. The supervisor then stops
its isolated server and database and returns successfully. The profile run
directory contains the generated
`animation-input-script.json`, the per-render-frame `animation-state.jsonl`,
the attack PNG, and the ordinary client/server logs. `just tactical-status`
prints that run directory.

The JSONL record includes the requested command and input, controller
transform, replicated authoritative `SkeletonState`, client-predicted
presentation shadow, semantic `AnimationEvaluation`, resolved clip weights
and sample times, endpoint parity, whole-body mirror coordinates,
phase prediction/correction deltas,
authoritative phase measurements, pending drift correction, any presentation
crossfade, wall-clock time, and the latest render-schedule completion counter.
After final pose evaluation and transform propagation, each record also
contains the global translation, rotation, and scale of every authored
animation target. PresentMon remains the independent authority for actual
swapchain presentation. This is the diagnostic boundary at the pose actually
submitted for rendering; it does not replace the real network or animation
path.

Only the bounded `diagnostic` profile enables the per-frame JSONL log by
default. Interactive `animation` and `combat` sessions avoid an unbounded log;
launch the native client with an explicit `--animation-log PATH` when a manual
session needs one.

On Windows the bounded diagnostic launcher also starts PresentMon when it is
available and writes `presentmon-<session>.csv` beside the JSONL log. This
records ETW display/presentation timing independently of Bevy's update loop.
Pass `presentation_trace=off` to disable it or
`presentation_trace=required` to fail startup when PresentMon cannot run (or
to force it for an interactive profile). `PRESENTMON_PATH` overrides PATH and
standard-location discovery.

For presentation A/B tests, pass `present_mode=auto-vsync`,
`auto-no-vsync`, `fifo`, `fifo-relaxed`, `mailbox`, or `immediate` to
`just tactical-play`. The default remains `auto-vsync`; unsupported explicit
modes are reported by the graphics backend rather than silently selected by
the launcher.

The native client also accepts custom files through `--input-script PATH` and
`--animation-log PATH`. A script has this shape:

```json
{
  "commands": [
    { "type": "rotate", "degrees_right": 90.0 },
    { "type": "move", "direction": "forward", "input_speed": 0.5, "duration_seconds": 2.0 },
    { "type": "guard", "raised": true },
    { "type": "wait", "duration_seconds": 0.5 },
    { "type": "attack", "duration_seconds": 0.25 },
    { "type": "screenshot", "path": "C:/capture/attack.png" },
    { "type": "wait_for_signal", "path": "C:/capture/ready.json" },
    { "type": "wait", "duration_seconds": 0.5 }
  ]
}
```

Movement directions are `forward`, `backward`, `left`, and `right`.
`guard` changes the persistent aiming state. `attack` presses the ordinary
preferred-attack control once and then observes neutral input for
`duration_seconds`; it requires raised guard under normal gameplay rules.
`screenshot` captures the gameplay window directly through Bevy, without OBS.
`wait_for_signal` holds neutral input until its file exists, which lets a
capture supervisor release movement only after recording is ready. Add
`--exit-after-script` for bounded unattended captures.

The gameplay camera runs with bloom disabled and fixed four-sample MSAA.
`minimal` omits the remaining optional presentation features:

```powershell
just tactical-play diagnostic 24920 no-shadows
just tactical-play diagnostic 24920 minimal
```

The normal client uses a 64×64 generated atmosphere environment map.

The same presets are available on the native client through
`--graphics-preset`.

Walk support telemetry remains continuous through its cycle. As locomotion
blends toward run, support narrows around each foot contact. At 5.5m/s the
quarter-cycle run flight unloads both legs for roughly 90-110ms and presents
0.10-0.30m of sole clearance. Contact-phase sole clearance must remain between
-0.02m and 0.04m. When terrain IK is explicitly enabled, high
support retains the foot's world-space horizontal plant until release. Only a
meaningfully supported leg enters the analytic terrain solve; the swing leg
keeps its authored FK and action poses opt out until they expose explicit foot
contact semantics. Idle continues to support both feet.

The replicated skeleton also carries the shared 64 Hz locomotion sample tick,
observed world velocity/acceleration, alternating contact sequence, and landing
sequence/impact. The client transforms acceleration through the current body
frame and advances retained lean only once per authoritative tick, including
bounded coalesced gaps. A hard stop retains the effective authored locomotion
pose and releases it to exact idle over a fixed-tick 0.18-second crossfade,
preventing the sparse run/idle clips from switching in one frame. Landing
response compresses once on a real airborne landing, retains both
pre-compression world foot plants through recovery, and solves the actual
hip/knee chains back to them; it never translates or stretches thigh roots.
Stationary and stopping ordinary locomotion blends both feet back to full
support.

Rendering uses a client-only shadow of `SkeletonState`. Between authoritative
samples it advances gait phase from the most recently measured physical speed
and smooths the displayed local/world velocity. Minor authoritative phase
differences are treated as packet-timing jitter. Larger persistent drift is
low-pass filtered before a slow bounded circular correction is applied, while
posture, actions, contacts, landings, and large discontinuities snap to
authority. This removes packet-cadence pose holds and packet-by-packet speed
modulation without predicting gameplay events or changing the replicated
component.

Contact and landing messages are deduplicated presentation hooks for future
audio/VFX. Plausible contact gaps reconstruct at most eight ordered alternating
contacts; resets, backward sequences, and larger gaps resynchronize silently.
Missed landing updates collapse to the latest observation rather than bursting.
An event's sample tick is the tick where its replicated sequence was observed,
not an invented historical contact timestamp.

Contact and landing counters have separate `ContactSequence` and
`LandingSequence` owners. Event coalescing uses checked forward gaps; retained
contact/report continuity separately permits wrapping counters. Presentation
messages carry one contact-or-landing payload. Capture reports preserve their
flat numeric sequence/tick fields and contact-foot labels, and audio projects
the payload sequence only at its deterministic seed boundary.

Authored catalogue frames use `AuthoredAnimationFrame`, distinct from simulation
sample ticks. Catalogue anchors retain that frame through motion selection;
loading converts it to checked clip seconds at the configured frame rate.

Terrain conformity defaults to `TerrainIkMode::Enabled`. In debug builds,
press `F8` to toggle its height, slope, and pelvis corrections. The animation
viewer separately starts without terrain conformity unless its selected scenario
requests terrain; per-frame scenario policy also permits raised tap-stop captures
and preserves the mid-stride comparison window. The log reports on or off;
authored FK, gait endpoint blending, torso stabilization, and procedural guard
stepping remain active. Ordinary flat-ground locomotion does not run the terrain
leg solver while the toggle is off.

In debug builds, `F7` switches both peers between normal and quarter-speed game
time. The server retains the latest validated analogue movement request across
missing unreliable input packets and restores Ahoy's fixed-loop input from it
before each movement step. That intent drives the controller only. Current
post-physics planar speed selects the idle/walk/run blend and determines stride
cadence, while acceleration is reserved for procedural body response. The
clock toggle therefore cannot directly change walk/run selection.

The procedural humanoid pass recognizes these case-sensitive bone names:

```text
body_world           root                 c_spine0 / c_spine1
c_spine2 / c_spine3  c_neck               c_head / c_camera
l_clavicle / r_clavicle                   l_uparm / r_uparm
l_lowarm / r_lowarm  l_wrist / r_wrist    l_weapon / r_weapon
l_upleg / r_upleg    l_lowleg / r_lowleg  l_foot / r_foot
l_ball / r_ball
```

Procedural binding and pelvis masks use the same exact bone roles: `root` is
the pelvis and `body_world` is the rig root. Other spellings, including
`ROOT` and `Root`, remain unbound and receive no special pelvis masking or
terrain-reference treatment. Topology rebuilds preserve the calibrated left
and right sole axes; each axis is captured once from the authored bind pose.

Finger, face, foot-articulation, and distributed twist bones retain authored FK.
They still participate in full-pose mirroring. `l_weapon`, `r_weapon`, and
`c_camera` are export-added attachment joints on the canonical MHR hierarchy.
Equipment removes each target's rolled authored bind frame before following its
live deformation; worn placeholders derive their +Y axis from semantic joint
pairs, while held weapons retain the character-space +Y tip convention.

The final client-only pose pass distributes bounded look across the actual
spine/neck chain, converts bounded pelvis compensation through its real parent,
and solves legs and optional hand targets across the MHR hierarchy without
overwriting authored twist locals. Foot slope alignment uses the authored bind
transform to derive its sole-up axis rather than assuming an MHR joint-local
cardinal axis. A primary hand socket drives a held weapon, then an optional
weapon-local secondary grip drives the off hand. These targets and constraints
are client-only and never extend replicated `SkeletonState`.

## Missing assets

Ordinary pose lookup first follows the pack's single fallback chain, then its
deterministic similar-pose chain. Attack availability is stricter because it is
a gameplay capability. A pack that defines `swing` or `thrust` owns that
complete main-hand set, and an absent family stays unavailable; only a pack
with neither motion inherits its parent's main-hand attacks. `offhand` resolves
independently through the parent chain. Missing, unloaded, zero-animation,
multiple-animation, or short motion files are unavailable.
Absent optional motion files are logged at info level while pose lookup uses
the available fallbacks, including mirrored poses. Other loading failures
remain errors, and invalid motion contents retain their validation warnings.
Every local or remote character also gets a generated T-pose safety net until
the base scene is available. Bind locals are reset before every animation
evaluation so partial clips cannot accumulate stale or procedural transforms.

## City ground and outdoor furniture

City streets and developed yards use one production material policy across
playable and distant ground. Metre-space cobble and gravel detail blends with
compacted earth, broken edges, static traffic wear, and weather-dependent
dampness. Accepted vendor, receiving, and horse-stop footprints contribute
local wear masks. Static traffic history adds seven carriage gauges, lateral
variation, and tangent-continuous turns at shared endpoints and interior
crossings. Turning front and rear axles leave overlapping marks in both travel
directions, constrained to the visible road/market union. Broad churn covers
most of the central carriageway; wheel marks break up within those deposits.

Traffic, churn, and road-union shoulders are baked once into 64-metre tiles at
four texels per metre. Neighboring tiles share world-space filter gutters, and
all overlapping ground patches sample the same masks. Ground meshes split at
tile boundaries while retaining canonical terrain support. The furniture capture
gate checks the ground masks are GPU resident, and its junction views show
turning continuity and axle variation. Ground meshes sample the same presented
terrain surface; material relief does not change tactical collision or create
physical ruts.

Vista construction shades each environmental sample once for its exact weather
snapshot, then interpolates those linear colours across terrain vertices and
LOD seams. The temporary sample fields stay local to one ring construction and
follow the scene sample bounds. Geometry, colour interpolation order, substrate
pigments and distant sward coverage remain unchanged. Playable-edge pigment is
prepared once with the same scene environment.

Whole foundations are selected conservatively against each ring’s output
rectangles before internal sides are matched. Their bounds include closed-cell
vertices and exposed cut faces. Every intersecting property retains its
original face order and exact clipping; the physical support and collision
representation remain complete. Selection stays local to preparation.

The vista partitioner scans ordered accepted faces once per ring and prepares
each face's rectangle bounds once. Per-rectangle buffers retain source triangle
order; complete chunks retain clipping, normals, pigments and mesh indices.
These buffers contain only current mesh output and are released after
preparation. They do not retain another terrain or collision representation.

Operable windows retain checked scene positions/directions and positive leaf
dimensions through installation and presentation. The closure mesh cache accepts
`LeafDimensions` and converts to the cuboid mesh contract at its explicit native
cache/mesh adapter. Fixed glazing still admits thin or degenerate cuboid geometry.
Cache keys, shared handles and material selection keep their native layouts.
Core's paired `SceneWindowPose` supplies the converted leaf and native rotation.
Building closure visibility and shutter lighting carry `SceneBuildingId` and
`OpeningAssemblyId` through their joins. Material palette selection extracts the
native building number only at the existing deterministic seed/hash adapter.
Fixed bar presence uses the named `WindowBarPresence` enum in both scene APIs
and the serialized `bars` field.

Window animation and catch decisions remain transient server state. The mutable
controller's current angle and ordinary toggle `bool` are a documented #770
handoff under #765; distinguishing controller missing/blocked outcomes is outside
the selected #794 geometry change. Generator admission belongs to #766 and the
shared architectural-to-scene conversion belongs to #767.

Outdoor furniture arrives as compact immutable recipe references and normal
entity transforms. Shared mesh handles and the building material palette
render each accepted instance. Small furniture fades over 180-230 metres;
canvas stalls remain visible to 350-450 metres. Market and frontage placement
extends through the nearest vista ring. Distant furniture shares the production
recipe renderer but receives no physics or ordinary entity replication.
The core owns the clipped vista cells and vertex-height policy used by both
placement and terrain rendering, including seams and LOD morphs.
`python scripts/capture_furniture_review.py --output target/furniture-review`
captures the production implementation with GPU residency and material checks.

## Art-demo cloud assets

The fixed city and oak exhibits embed deterministic initial cloud-shell bakes,
so selecting either exhibit performs no procedural cloud bake on the browser
main thread. Each bake has a generated `.scene-digest` identity; the exhibit
refuses stale output rather than silently baking during navigation. Regenerate
and verify both assets after changing cloud bake logic or either tactical-scene
fixture:

```sh
cargo test -p adventuresim-tactical-client --bin art-demo \
  regenerate_art_demo_cloud_assets -- --ignored --nocapture
```

Production tactical scenes do not use these assets and retain runtime cloud
animation.

## Terrain comparison captures

The `terrain-grounding` capture profile requires explicit frozen world-space
cameras through `--city-cameras`. It renders at 2240 × 1260 physical pixels,
independent of desktop scaling. The image manifest reports those same physical
dimensions. Other capture profiles retain their standard 1280 × 720 images;
scene-performance measurements use a separate 2560 × 1440 offscreen target.
Cameras, time, weather, exposure and physical member selection must be fixed
when comparing terrain support across generated products and building LODs.
Explicit capture members are prepared for playable presentation only after the
unchanged input has reconstructed its accepted terrain. Their exact programmes,
placements and floor elevations are retained, and their distant drawing entries
are suppressed. The existing authoritative projectors generate each selected
owner's enclosure and garden against that same accepted terrain. The saved
input and scene digest identify the authoritative
source; `fixed-camera-contract.json` records this presentation selection.
Ordinary images and wireframe/collision diagnostics are separate evidence.
