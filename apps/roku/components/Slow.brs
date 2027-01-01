' What takes a Roku a few seconds: 100,000 rounds for a PIN or a password.
' `want` is {pin, typed} and `done` says {right}; or {password, salt, rounds, nonce, device}, and `done` says {proof}.

sub init()
    m.top.functionName = "work"
end sub

sub work()
    w = m.top.want
    if w.pin = invalid then
        m.top.done = { "proof": proofOf(w.password, w.salt, w.rounds, w.nonce, w.device) }
        return
    end if
    ' After the first right PIN a short sum is kept, so the next time it is told at once.
    short = hexOf(sha(bytesOf(w.pin.salt + w.pin.hash + w.typed)))
    name = "pin." + left(w.pin.hash, 16)
    before = kept(name)
    if before <> "" then
        m.top.done = { "right": (before = short) }
        return
    end if
    fits = (hexOf(slowKey(bytesOf(w.typed), unhex(w.pin.salt), 100000)) = lcase(w.pin.hash))
    if fits then keep(name, short)
    m.top.done = { "right": fits }
end sub
