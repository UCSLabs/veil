# Veil

Peer-to-peer video calling. These are the words Veil uses for what a person sees and sends in a call.

## Video effects

**Effect**:
A change Veil makes to this device's camera picture before anyone sees it, including the person's own self-view.
_Avoid_: Processing, enhancement

**Filter**:
An Effect that changes the colour or tone of the whole picture, such as brightness, warmth or black-and-white.
_Avoid_: Lens, AR effect, face effect

**LUT** (planned, FX-01):
A colour look-up table file (`.cube`) that the person imports and uses as a Filter.
_Avoid_: Preset, profile, grade (alone)

**Strength** (planned, FX-01):
How much of an Effect is applied, from 0% (the original picture) to 100% (the full Effect).
_Avoid_: Intensity, amount, opacity

**Background blur**:
An Effect that blurs everything in the picture except the person in front of the camera.
_Avoid_: Portrait mode, bokeh, blur (alone)

**Blur add-on**:
An optional download, made only when the person asks for it, that lets Background blur trace the person's outline more precisely. Veil works fully without it.
_Avoid_: Plugin, pack, premium, model (alone), HD blur

## Screen sharing

**Share picker**:
Veil's own window for choosing what to share and which part of it.
_Avoid_: Source list, share dialog

**System chooser**:
The desktop's own dialog for choosing a screen or window to share, used where Veil is not allowed to list them itself. Veil only learns what the person picked there.
_Avoid_: Portal, permission prompt

**Computer sound** (planned, SHARE-01):
The sound a device is playing, which the person can choose to send with a screen share. It never includes Veil's own call audio.
_Avoid_: System audio, desktop audio, loopback

## Sound

**Echo**:
Other people's voices coming back to them because this device's microphone picked up what Veil played through its speakers or headset. Sound from other apps is not Echo.
_Avoid_: Feedback, loopback, bleed

**Cancel echo**:
Veil removing Echo from this device's microphone sound during a call, before anyone hears it.
_Avoid_: AEC, echo suppression, echo removal

## Reaching a call

**Public address**:
An address on the internet, as opposed to a private home-network or loopback address. Having one does not mean anyone outside can use it.
_Avoid_: External IP, WAN address

**Way in**:
A Public address that guests outside the host's network can actually reach: the router opened a port for it, the person forwarded and entered it by hand, or an outside check reached it, or a public rendezvous and relay is set.
_Avoid_: Reachable (alone), open, exposed

## Joining a call

**Lobby**:
Where a guest waits until the host (or a moderator) lets them in or turns them away.
_Avoid_: Waiting room, queue, waiting list

**Knock**:
A guest asking to join a call, using a one-time invite. A knock waits in the Lobby unless the host has the Lobby off.
_Avoid_: Join request, Hello (alone), knocker

**Port knock**:
The proof a dialler sends in its first packet that it already knows the device key of the call port it is dialling. It is not a Knock.
_Avoid_: Knock (alone)

**Display name**:
The name a person chose for themselves and shows to others. Nobody checks it; the safety number is what shows who someone is.
_Avoid_: Username, nickname, identity, verified name
