# DeLorean flight prototype

This is a local test of the supplied Back to the Future V 2.3.2 car on the VISE 1.0.2.1 profile. The launcher expects the prepared files in `work/bttf-check/runner` on this PC. A clean Git checkout alone cannot launch the car.

## Drive

Close any other VODKA session. Double-click **Drive DeLorean.cmd** or run the following from the vehicle-workshop directory.

```powershell
.\tools\delorean\launch.ps1
```

For pedestrian suppression during a test, add `-Quiet`. Use **P** to toggle it in the running session. It reduces ambient spawns and clears nearby non-mission pedestrians and animals on foot. It skips occupied vehicles and scenario actors. Traffic can still cross your path.

Wait for free roam. Stand on foot facing at least five meters of clear, flat pavement, away from walls and overhead wires. Press **U** to spawn and enter the car or reuse an empty driver seat nearby. The spawn check tests for vehicles, not buildings or other obstacles.

| Control | Action |
| --- | --- |
| Insert or F4 / R1 + D-pad Left | Open the VISE menu with the default bindings |
| F7 | Toggle private test character protection. Starts off on a fresh launch. Vehicle damage stays enabled |
| H or left stick click | Lift into hover, land, or cancel a landing |
| W / S or right / left triggers | Fly forward at up to about 110 mph or reverse. Release to brake |
| A / D or left stick left / right | Turn |
| Left stick back / forward | Pull back to climb, push forward to descend. Center to hold altitude. Pulling back past 55% also cancels automatic landing |
| Page Up / Page Down | Climb or descend. These override the stick |
| Shift or right bumper while flying forward | Boost to about 136 mph |
| J | Open or shut both gull-wing doors when stopped |
| I | Toggle the cabin lamp. Opening the gull-wing doors with J also turns it on |
| L | Headlights in this private profile. Home / End replace J / L for looking sideways |
| Tap D-pad Down or press Y | Cycle 2015, 1985, return time, and a custom entry if present. Release within 0.45 seconds for one step |
| Hold D-pad Up | Arm or cancel after 0.65 seconds. Release and hold again to toggle back |
| T | Arm or disarm the time circuits |
| N | Enter a destination as MMDDYYYYhhmm, using a 24-hour clock. Enter confirms, Backspace corrects, N cancels |

Before takeoff, check the indicator beside the altitude while parked. Pulling back should show **CLIMB** and pushing forward should show **DESCEND**. It previews your input in road mode.

For a first jump, lift off, climb above obstacles, hold **D-pad Up** or press **T**, then hold **RT** or **W**. Boost is optional. At 88 mph forward the script requests the selected game date and time and checks the result. After a successful jump the previous departure becomes the selected return destination. Re-arm for the return. The keypad accepts 1970 through 2037 as a conservative input range. Other than the tested dates, game support varies.

Land over open ground. The wheels remain folded through descent. Below 2.25 m the script slows the approach and allows time for the four wheels to turn upright. Gravity and collision remain enabled. Do not leave the car or reload the script in flight.

## Visual effects

Hover lights the folded rims in gold and pulses the green underbody bars. With the time circuits armed, the coils brighten from 55 mph and sparks appear at 60 mph. The front flare and twin orange trails build from 65 mph to full brightness at 80 mph. At 88 mph the jump leaves the trails at the departure point for 1.5 seconds.

The renderer uses lights and projected graphics for sparks and flames. Keep game fire, explosion and particle emitters out of this script. The overlay has no scenery depth test and hides the flame graphics in the cabin. Ordinary driving and collision damage still apply.

## Scope

The isolated profile has its own save copy, mod files, bindings and plugins. The launcher reads the normal game and cache locations, uses the private data folder and disables the developer bridge. The script simulates flight and changes the world clock. It does not change historical scenery or load GTA V scripts, missions, or cutscenes.

The small digital speedometer and three time rows are drawn over the instrument faces in the cabin camera. The amber row shows dashes until the first successful jump. The flux capacitor pulses faster when armed. The cabin uses local lights for reflections, and the readouts use projected graphics that can show through obstructions or drift at extreme viewing angles. The original analog needles and switches remain static.

On this branch the converter and preview attach the selected YFT parts from a `bttf-kit` directory beside `dmc12.yft` and `dmc12_hi.yft`. Include only one compatible set of parts. The converter transforms the vent inserts from bumper space. The prepared example is in `work/bttf-check/kit/imports/dmc12`.

Build the wheel plugin with `build-fold.ps1` using the local VISE SDK. It uses a private copy of its four-wheel stance controller with the camber limit extended for the fold. The plugin checks the game build and vehicle model and relies on a flight heartbeat. Rebuilding it produces `work/bttf-check/fold/dmc-fold.asi`. Copy that file into the private runner's plugins folder only with the game closed.

## Normal VISE profile

Use Workshop to register the converted `dmc12_gta5` vehicle first. With the private plugin and sounds prepared, run `python tools/delorean/stage-normal.py work/dmc-staging` with a new destination. With the game closed, back up the normal profile and copy the staged plugin and scripts into its existing folders. Keep the existing VISE menu and bindings. Private protection and pedestrian controls are excluded.

The normal profile uses **B** for flight, **O** for doors and **M** for cabin lighting. Spawn with **U**. The controller bindings are the same as in the private profile.

The recorded landing is in `work/bttf-check/DeLorean-landing.mp4`. The converted assets, game and SDK are local dependencies and are not bundled in this tools directory.

## Flight audio

The flight sound has two layers. Lift continues at a standstill, while thrust rises with forward or reverse speed and climbing. Both fade when the wheels deploy or the driver exits. The controller's door, jump and mode sounds play independently. These layers use the OIV's hover, idle and boost samples. The GTA V Deluxo sound bank is not part of this profile.

The prepared WAVs are already in the private profile. To rebuild them from the supplied archive, use Python with NumPy, SciPy and soundfile from the repository root.

```powershell
python -B tools/delorean/flight_audio.py "$HOME\Downloads\209e41-BTTFV2.3.2.oiv" work/bttf-check/runner/scripts/dmc
```

Adjust the two volume values in `flight_audio.luau` to change the mix. The launcher copies the script on the next run.
