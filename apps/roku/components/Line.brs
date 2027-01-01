' The one line to LectusPlay Home. It runs as long as the app and carries all questions of the pages, several at a time.

sub init()
    m.top.functionName = "work"
end sub

sub work()
    m.port = createObject("roMessagePort")
    m.top.observeField("ask", m.port)
    m.jobs = {}
    m.top.ready = true
    while true
        e = wait(250, m.port)
        if type(e) = "roSGNodeEvent" then
            begin(e.getData())
        else if type(e) = "roUrlEvent" then
            finish(e)
        end if
        late()
    end while
end sub

sub begin(q as Object)
    w = q.what
    u = createObject("roUrlTransfer")
    u.setMessagePort(m.port)
    u.setUrl(w.url)
    u.retainBodyOnError(true)
    if left(w.url, 6) = "https:" then
        u.setCertificatesFile("common:/certs/ca-bundle.crt")
        u.initClientCertificates()
    end if
    if w.token <> "" then u.addHeader("Authorization", "Bearer " + w.token)
    if w.body <> "" then u.addHeader("Content-Type", "application/json")
    sent = false
    if w.how = "POST" then
        sent = u.asyncPostFromString(w.body)
    else
        if w.how <> "GET" then u.setRequest(w.how)
        sent = u.asyncGetToString()
    end if
    if not sent then
        q.answer = { "code": 0, "why": "", "text": "", "data": invalid }
        return
    end if
    clock = createObject("roTimespan")
    clock.mark()
    m.jobs[u.getIdentity().toStr()] = { "u": u, "q": q, "clock": clock, "patience": w.patience, "token": w.token }
end sub

sub finish(e as Object)
    k = e.getSourceIdentity().toStr()
    j = m.jobs[k]
    if j = invalid then return
    m.jobs.delete(k)
    code = e.getResponseCode()
    if code < 0 then code = 0
    t = e.getString()
    d = invalid
    first = left(t, 1)
    if first = "{" or first = "[" then d = parseJson(t, "i")
    why = ""
    if code >= 300 and first = "{" and d <> invalid then
        if d.why <> invalid then why = d.why
    end if
    ' This device was let go.
    if code = 401 and why = "token" and j.token <> "" then m.top.gone = true
    j.q.answer = { "code": code, "why": why, "text": t, "data": d }
end sub

' Whoever does not answer in time does not answer at all.
sub late()
    over = []
    for each k in m.jobs
        j = m.jobs[k]
        if j.clock.totalMilliseconds() > j.patience then over.push(k)
    end for
    for each k in over
        j = m.jobs[k]
        m.jobs.delete(k)
        j.u.asyncCancel()
        j.q.answer = { "code": 0, "why": "", "text": "", "data": invalid }
    end for
end sub
