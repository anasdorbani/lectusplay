# Home behind a reverse proxy

For people who have a domain and a proxy already. Everybody else is better off with Tailscale: nothing of the home is open to the world then.

1. Take the file for your proxy: [Caddyfile](Caddyfile), [nginx.conf](nginx.conf) or [traefik.yml](traefik.yml). Change the name in it.
2. In LectusPlay: Settings, Away from home, "An address of your own". Type the address, `https://films.example.org`, and switch it on. Before that Home refuses it.
3. Does the proxy run on another computer, or in a container of its own? Then Home sends it away until you allow it. The page shows its address. A container may get another address each time, so give its network, such as `172.18.0.0/16`.
4. Give everybody a password. From outside a new device gets in with a name and a password or with a code, and in no other way.

What the proxy has to do, whichever it is:

- HTTPS with a certificate that browsers accept. Home answers nobody who came without.
- Hand on the name that was asked for (`Host`), and say who asks (`X-Forwarded-For`) and how (`X-Forwarded-Proto`). A proxy that says nothing of itself looks like a device at home.
- Let WebSocket through, and leave a quiet answer open for a minute.
- Never open port 18333 of Home itself to the internet.

## Tailscale with a certificate

The apps need nothing for Tailscale: they find Home there by themselves. Only a browser may want HTTPS. Switch on "HTTPS Certificates" in the settings of your Tailscale network, then on the computer of Home:

    tailscale serve --bg 18333

It prints the address, `https://<computer>.<network>.ts.net`. Only your own devices reach it, so there is nothing to allow in Home. `tailscale funnel` opens it to the whole world: Home refuses that.
