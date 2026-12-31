# My devices do not find each other

Look for what you see.

## LectusPlay Home is not found

1. Is it running? Open its address with `:18333` behind it in a browser. Without Docker, `lectusplay-home status` says it too.
2. Is the device in the same Wi-Fi, and not in a guest network?
3. With a VPN on the device, allow LAN connections in the VPN app and connect it again.
4. On Windows and Mac, allow LectusPlay Home in the firewall.
5. Then type the address yourself: **Type an address** on the page where you sign in (on a TV: **Type its address**).

With another port than 18333, devices never find it by themselves. Type the address with the port.

## It does not work away from home

As the admin, open Settings, **Away from home**: it says what is missing. The device has to be opened once at home after Tailscale is on, so that it learns the address. See [Away from home](away.md#steps).

## The phone cannot open the remote

Are both in the same Wi-Fi? With a VPN on the TV, allow LAN connections in the VPN app and connect it again.

## My place is not the same on another device

Is **Progress and history** on, in Settings, Your devices, on both? Is it the same person? The reload icon there brings everything up to date at once.

## I forgot my password

The admin sets a new one for everybody else, in Settings, People.

If you are the admin and one of your devices is still signed in, set a new one there, also in Settings, People. Otherwise make a new one on the computer of the server. With Docker:

```bash
docker exec -it lectusplay-home /lectusplay-home password NAME
```

Without Docker:

```bash
lectusplay-home password NAME
```
