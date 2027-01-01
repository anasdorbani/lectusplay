' SHA-256 and what is made of it, by the Roku itself. Only for tasks: some of it takes seconds.

function bytesOf(t as String) as Object
    b = createObject("roByteArray")
    b.fromAsciiString(t)
    return b
end function

function unhex(t as String) as Object
    b = createObject("roByteArray")
    b.fromHexString(t)
    return b
end function

function hexOf(b as Object) as String
    return lcase(b.toHexString())
end function

function sha(b as Object) as Object
    d = createObject("roEVPDigest")
    d.setup("sha256")
    return unhex(d.process(b))
end function

function hmac(key as Object, b as Object) as Object
    h = createObject("roHMAC")
    h.setup("sha256", key)
    return h.process(b)
end function

' a XOR b: BrightScript has no word for it.
function xor(a as Integer, b as Integer) as Integer
    return (a or b) - (a and b)
end function

' PBKDF2-HMAC-SHA256, one block. The sum is kept in eight whole numbers, which is much faster than in 32 bytes.
function slowKey(secret as Object, salt as Object, rounds as Integer) as Object
    h = createObject("roHMAC")
    h.setup("sha256", secret)
    first = createObject("roByteArray")
    first.append(salt)
    for each x in [0, 0, 0, 1]
        first.push(x)
    end for
    u = h.process(first)
    ' Whether a place in the bytes is counted in bytes, or in whole numbers.
    each4 = 4
    if unhex("0000000001000000").getSignedLong(4) = 0 then each4 = 1
    o = createObject("roArray", 8, false)
    for k = 0 to 7
        o[k] = u.getSignedLong(k * each4)
    end for
    for n = 2 to rounds
        h.reinit()
        u = h.process(u)
        for k = 0 to 7
            a = o[k]
            b = u.getSignedLong(k * each4)
            o[k] = (a or b) - (a and b)
        end for
    end for
    ' Back into bytes, in the order in which this Roku reads a number.
    out = createObject("roByteArray")
    little = out.isLittleEndianCPU()
    for k = 0 to 7
        v = o[k]
        p = [v and 255, (v >> 8) and 255, (v >> 16) and 255, (v >> 24) and 255]
        for n = 0 to 3
            if little then out.push(p[n]) else out.push(p[3 - n])
        end for
    end for
    return out
end function

' What proves a password without telling it (docs/home.md, "Signing in with a name and a password").
function proofOf(password as String, saltHex as String, rounds as Integer, nonce as String, device as String) as String
    key = hmac(slowKey(bytesOf(password), unhex(saltHex), rounds), bytesOf("Client Key"))
    sign = hmac(sha(key), bytesOf(nonce + device))
    o = createObject("roByteArray")
    for n = 0 to 31
        o.push(xor(key[n], sign[n]))
    end for
    return hexOf(o)
end function
