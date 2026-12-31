# Away from home

At the end you play the films on your computer at home from another place, such as a hotel. It works over **Tailscale**, a separate app that connects your own devices to each other in private.

## What you need

- [LectusPlay Home](home-setup.md), running at home on a computer that stays on.
- Tailscale on that computer and on the device you take along, signed in to the same account there. LectusPlay does not install it for you.
- Internet at home that can send as fast as your films need. Home sends a film at its full size.

## Steps

1. Install Tailscale on the computer with LectusPlay Home and sign in.
2. Install Tailscale on the phone, tablet or laptop, sign in to the same account, and turn it on.
3. In Tailscale, look up the address of the computer at home. It begins with `100.`, such as `100.64.0.5`.
4. In LectusPlay on the device, choose **Sign in to my home**, then **Type an address** (on a TV: **Type its address**), and type that address. Sign in with your name and password.

**Has the device joined at home already?** Then it knows only the address at home. The admin opens Settings, Your devices, **Leave**, and signs in again with the Tailscale address. What is on the device stays. That address works at home too, as long as Tailscale is on.

**In a browser** you need no app: open `http://100.64.0.5:18333`, with your own address in it.

## It worked when

Turn off the Wi-Fi on the phone and open a film with its mobile internet. It plays, and your place is kept.

## Limits

- Films play over the internet. They cannot be saved for a flight.
- Home does not make a smaller stream for a slow connection. If a film stops to load, choose a smaller version if you have one.
- Phones run one VPN at a time. While another VPN is on, Tailscale is off.
- Not every TV has Tailscale.

## Do not open the port

Do not open port 18333 to the internet in your router. LectusPlay Home speaks plain HTTP and is made for your own network. It answers only devices of the home network and of Tailscale.
