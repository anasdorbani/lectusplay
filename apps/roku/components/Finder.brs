' Finds LectusPlay Home: where it was, at an address somebody typed, or by asking every address of the home network (docs/home.md, "Finding it").
' `want`: {at, token, home, scan}. `found`: {state, homes: [{at, base, id, name, new, logins}]}, where state is
'   proven    the Home this Roku has joined, and it has shown that it is the one
'   open      Homes to join
'   stranger  another Home answers at the address of the one that was joined
'   none      nobody answers

sub init()
    m.top.functionName = "work"
end sub

sub work()
    w = m.top.want
    m.port = createObject("roMessagePort")
    other = false
    if w.at <> "" then
        at = placeOf(w.at)
        if at <> "" then
            l = askAll([at], 1, 6000)
            for each h in l
                if w.token = "" then
                    tell("open", [h])
                    return
                end if
                if proves(h, w) then
                    tell("proven", [h])
                    return
                end if
                other = true
            end for
        end if
    end if
    if w.scan = true then
        l = askAll(around(), 32, 900)
        if w.token = "" then
            if l.count() > 0 then
                tell("open", l)
                return
            end if
        else
            ' It may have another address by now.
            for each h in l
                if h.id = w.home then
                    if proves(h, w) then
                        tell("proven", [h])
                        return
                    end if
                end if
            end for
        end if
    end if
    if other then tell("stranger", []) else tell("none", [])
end sub

sub tell(state as String, homes as Object)
    m.top.found = { "state": state, "homes": homes }
end sub

' An address as Home writes it itself: "192.168.1.20:18333", or "https://films.example.org"; "" when it is none.
function placeOf(typed as String) as String
    t = lcase(typed.trim())
    https = (left(t, 8) = "https://")
    if https then t = mid(t, 9)
    if left(t, 7) = "http://" then t = mid(t, 8)
    for each x in ["?", "#"]
        t = t.split(x)[0]
    end for
    host = t.split("/")[0]
    path = mid(t, len(host) + 1)
    ' The page for TVs, as it is typed on other TVs.
    if right(path, 1) = "/" then path = left(path, len(path) - 1)
    if right(path, 3) = "/tv" then path = left(path, len(path) - 3)
    p = host.split(":")
    if p[0] = "" or p.count() > 2 or instr(1, host, " ") > 0 then return ""
    port = 18333
    if https then port = 443
    if p.count() = 2 then port = p[1].toInt()
    if port < 1 or port > 65535 then return ""
    if not https then return p[0] + ":" + port.toStr()
    if port = 443 then return "https://" + p[0] + path
    return "https://" + p[0] + ":" + port.toStr() + path
end function

function baseOf(at as String) as String
    if left(at, 8) = "https://" then return at
    return "http://" + at
end function

' Every other address of the home networks of this Roku.
function around() as Object
    l = []
    ips = createObject("roDeviceInfo").getIPAddrs()
    for each k in ips
        p = ips[k].split(".")
        if p.count() = 4 then
            for n = 1 to 254
                if n <> p[3].toInt() then l.push(p[0] + "." + p[1] + "." + p[2] + "." + n.toStr() + ":18333")
            end for
        end if
    end for
    return l
end function

function fetch(url as String) as Object
    u = createObject("roUrlTransfer")
    u.setMessagePort(m.port)
    u.setUrl(url)
    if left(url, 6) = "https:" then
        u.setCertificatesFile("common:/certs/ca-bundle.crt")
        u.initClientCertificates()
    end if
    return u
end function

' Asks so many at a time, each for so long. Gives those that are a LectusPlay Home.
function askAll(l as Object, many as Integer, patience as Integer) as Object
    homes = []
    jobs = {}
    at = 0
    while at < l.count() or jobs.count() > 0
        while at < l.count() and jobs.count() < many
            u = fetch(baseOf(l[at]) + "/v1/hello")
            if u.asyncGetToString() then
                c = createObject("roTimespan")
                c.mark()
                jobs[u.getIdentity().toStr()] = { "u": u, "at": l[at], "clock": c }
            end if
            at = at + 1
        end while
        e = wait(50, m.port)
        if type(e) = "roUrlEvent" then
            k = e.getSourceIdentity().toStr()
            j = jobs[k]
            if j <> invalid then
                jobs.delete(k)
                t = e.getString()
                if e.getResponseCode() = 200 and left(t, 1) = "{" then
                    h = mapOf(parseJson(t, "i"))
                    if txt(h.app) = "lectusplay-home" then homes.push({ "at": j.at, "base": baseOf(j.at), "id": txt(h.id), "name": txt(h.name), "new": yes(h["new"]), "logins": yes(h.logins) })
                end if
            end if
        end if
        over = []
        for each k in jobs
            if jobs[k].clock.totalMilliseconds() > patience then over.push(k)
        end for
        for each k in over
            jobs[k].u.asyncCancel()
            jobs.delete(k)
        end for
    end while
    return homes
end function

' Whether this is the Home that was joined: only that one can answer so (docs/home.md, "Away from home"). The token is not sent before.
function proves(h as Object, w as Object) as Boolean
    nl = chr(10)
    nonce = createObject("roDeviceInfo").getRandomUUID().replace("-", "")
    both = hmac(sha(bytesOf(w.token)), bytesOf("lectusplay proof"))
    who = hexOf(hmac(both, bytesOf("device" + nl + nonce + nl + h.at)))
    u = fetch(h.base + "/v1/prove")
    u.addHeader("Content-Type", "application/json")
    if not u.asyncPostFromString(formatJson({ "nonce": nonce, "at": h.at, "who": who })) then return false
    e = wait(8000, m.port)
    if type(e) <> "roUrlEvent" then
        u.asyncCancel()
        return false
    end if
    t = e.getString()
    if e.getResponseCode() <> 200 or left(t, 1) <> "{" then return false
    return txt(mapOf(parseJson(t, "i")).proof) = hexOf(hmac(both, bytesOf("home" + nl + nonce + nl + h.at + nl + w.home)))
end function
