# Away from home

At the end you play the films on your computer at home from another place, such as a hotel. It works over **Tailscale**, a separate app that connects your own devices to each other in private.

## What you need

- [LectusPlay Home](home-setup.md), running at home on a computer that stays on.
- Tailscale on that computer and on the device you take along, signed in to the same account there. LectusPlay does not install it for you.
- LectusPlay Home and the apps in version 0.4 or later.

## Steps

1. As the admin, open Settings, **Away from home**. It says how far you are, and what the next step is.
2. Install Tailscale on the computer with LectusPlay Home and sign in.
3. Install Tailscale on the phone, tablet or laptop, sign in to the same account, and turn it on.
4. Open LectusPlay there once while you are at home.

A device that has joined learns the new address by itself. At home it uses the near way, away the other one. You change nothing.

**A new device, away from home:** choose **Sign in to my home**, then **Type an address** (on a TV: **Type its address**). The address begins with `100.`, such as `100.64.0.5`. Tailscale shows it.

**In a browser** you need no app: open `http://100.64.0.5:18333`, with your own address in it.

## It worked when

Turn off the Wi-Fi on the phone and open a film with its mobile internet. It plays, and your place is kept.

## Limits

- Your internet at home has to send the film. Is it slow? The admin sets the largest size away from home in Settings, Library, or you choose a smaller **Quality** in the player.
- For a flight, [take the film along](downloads.md).
- We tried the way through Tailscale in tests, not yet from a real mobile network.
- Phones run one VPN at a time. While another VPN is on, Tailscale is off.
- Not every TV has Tailscale.

## An address of your own

Do you have a domain and a reverse proxy, such as Caddy, nginx or Traefik? Then LectusPlay Home can answer at an address like `https://films.example.org`, without Tailscale. It is off at first.

1. Set up the proxy with [one of these files](../../apps/home/proxy/README.md).
2. In Settings, Away from home, **An address of your own**, type the address and switch it on.
3. Give everybody a good password. This door is open to the whole internet.

Links for [guests](together.md#a-link-for-a-guest) elsewhere need such an address.

## Do not open the port

Do not open port 18333 to the internet in your router. LectusPlay Home speaks plain HTTP and is made for your own network. It answers only devices of the home network and of Tailscale.
