' LectusPlay for Roku: a client of LectusPlay Home. Everything is in components/, this only opens the window.
sub main()
    screen = createObject("roSGScreen")
    port = createObject("roMessagePort")
    screen.setMessagePort(port)
    scene = screen.createScene("MainScene")
    screen.show()
    scene.observeField("leave", port)
    while true
        e = wait(0, port)
        if type(e) = "roSGScreenEvent" then
            if e.isScreenClosed() then return
        else if type(e) = "roSGNodeEvent" then
            screen.close()
        end if
    end while
end sub
