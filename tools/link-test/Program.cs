// SPDX-License-Identifier: MIT
using System.Net;
using System.Net.Sockets;
using System.Net.Security;
using System.Security.Cryptography;
using DsiMusic.Wifi;
using Song = DSiMusic;

static void Check(bool ok)
{
    if (!ok) throw new InvalidDataException("v1 fixture mismatch");
}
static async Task SongTest(Wire wire)
{
    var pc = new Song.SongSender("Local", 42) { Pace = default };
    pc.State(Song.SongStatus.Playing, Song.SongCan.Seek, 4321, 123000, 1, 0);
    pc.Song("노래", "Artist", "Album", "Windows");
    pc.Cover(new ushort[96 * 96]);
    pc.Lyrics([new Song.WireLine(1, "one"), new Song.WireLine(5, new string('a', 120))]);

    bool seek = false, note = false;
    var batch = new byte[63 * 64];
    for (int round = 0; round < 50; ++round)
    {
        if (round == 1) Check(pc.Note(2, "test"));
        int pos = 0;
        long now = 10 * round;
        while (pos < batch.Length && pc.Next(now, 12345, batch.AsSpan(pos)))
        {
            pc.Sent(true, now);
            pos += 63;
        }
        byte[] reply = await wire.Song(batch.AsMemory(0, pos));
        for (int i = 0; i < reply.Length; i += 15)
            if (pc.Received(reply.AsSpan(i, 15), now, out var cmd))
            {
                seek |= cmd.Kind == Song.ReplyKind.Seek && cmd.Value == 8765;
                note |= cmd.Kind == Song.ReplyKind.NoteDone && cmd.Value == 0;
            }
        if (pc.Answered && pc.Share == 1 && seek && note) break;
    }
    Check(pc.Answered && pc.KeepsNotes && seek && note && pc.Share == 1);
    byte[] bye = new byte[63];
    bye[0] = 7;
    bye[1] = 1;
    await wire.Song(bye);
}
static async Task Session(Wire w, string dir, bool cut)
{
    const string track = "music/track.mp3", album = "music/곡/side.flac";
    byte[] data = new byte[210045];
    for (int i = 0; i < data.Length; i++) data[i] = (byte)(i / 333);
    var sha = SHA256.HashData(data);
    Check(await w.Theme("") == "soda");
    Check(await w.Hello() is { Version: 1, Card: 42, Counts: true });
    if (cut)
    {
        var file = Path.Combine(dir, "bytes.bin");
        File.WriteAllBytes(file, data);
        await w.Send(file, track, () => false, (_, _, _) => {});
        try { await w.Send(file, track, () => false, (_, _, _) => {}); throw new Exception("replaced"); }
        catch (DeviceError e) when (e.Status == 5) {}
        Check((await w.List("")).Any(e => e.Directory && e.Name == "music"));
        Check((await w.List("music")).Single().Size == data.Length);
        await w.Receive(track, file + ".out", data.Length, () => false, (_, _, _) => {});
        Check(File.ReadAllBytes(file + ".out").SequenceEqual(data));
        try
        {
            await w.SendOn(new MemoryStream(data), data.Length, sha, album, false, false,
                () => false, (n, _, _) => { if (n == 2 * Wire.Chunk) throw new EndOfStreamException(); });
            throw new Exception("no cut");
        }
        catch (EndOfStreamException) {}
        Console.Error.WriteLine("put, get, list, duplicate refusal, cut at 31744");
        return;
    }

    bool resumed = false;
    uint stamp = await w.SendOn(new MemoryStream(data), data.Length, sha, album, false, false,
        () => false, (n, _, speed) => { if (n == 2 * Wire.Chunk && speed == 0) resumed = true; });
    Check(resumed && stamp == 1234 && (await w.Folder("music/곡")).Single().Time == stamp);
    var sum = await w.Sum(album);
    int mid = (data.Length / 2 - 32768) & ~511;
    byte[] sample = [.. BitConverter.GetBytes(data.Length), .. data[..65536],
                     .. data[mid..(mid + 65536)], .. data[^65536..]];
    Check(sum.Size == data.Length && sum.Sum.SequenceEqual(SHA256.HashData(sample)));
    using var read = new MemoryStream();
    Check(await w.Fetch(album, read, data.Length, () => false, (_, _, _) => {}));
    Check(read.ToArray().SequenceEqual(data));
    await w.Track(Op.Play, track);
    await w.Track(Op.Enqueue, album);
    await w.Control(Transport.Toggle);
    await w.Control(Absolute.Volume, -12);
    await w.Control(Absolute.Seek, 1234);
    Check(await w.Info() is { Position: 1234, Volume: -12, Title: "노래" });
    Check(await w.Resume() is { Ms: 1234, Seconds: 123, Path: track });
    await w.Leave("resume=1\nat=6789\nlen=123\nsong=music/track.mp3\n"u8.ToArray());
    Check(await w.Resume() is { Ms: 6789 });
    await w.Heard("#heard 1 2026-12\n00000001\t3\t7\t120\t123\t0\tmusic/track.mp3\tSong\tArtist\n"u8.ToArray());
    await w.SendOn(new MemoryStream(data), data.Length, sha, "Drawer/2026-12/one.txt", false, false, () => false, (_, _, _) => {});
    await w.Note([.. new byte[16], .. "2026-12/one.txt\0\0\0\0"u8]);
    var book = "#sync 1\n12345678\t곡\n"u8.ToArray();
    await w.Book(book);
    Check((await w.Book()).SequenceEqual(book));
    await w.Trash(album);
    Check((await w.Folder("music/곡")).Count == 0);
    await SongTest(w);
    Console.Error.WriteLine("resume, matching, transport, records, PC song, cover, lyrics, seek and note OK");
}

// Schannel is on Windows, Mbed TLS in WSL. Pipe only ciphertext after the
// temporary enrollment. Neither OS needs to reach the other's network.
string dir = Path.Combine(Environment.CurrentDirectory, "fixture-" + Guid.Parse(args[1]).ToString("N"));
Directory.CreateDirectory(Path.Combine(dir, "roms"));
Directory.CreateDirectory(Path.Combine(dir, "_dsimusic"));
try
{
    File.WriteAllBytes(Path.Combine(dir, "roms", "dsi_music.nds"), []);
    using var id = Identity.Pair(Path.Combine(dir, "key", "test.bin"), dir, fixture: true);
    byte[] pair = File.ReadAllBytes(Path.Combine(dir, "_dsimusic", "wifi", "pairing.dat"));
    if (args[0] == "other")
    {
        var other = Path.Combine(dir, "other");
        Directory.CreateDirectory(Path.Combine(other, "roms"));
        Directory.CreateDirectory(Path.Combine(other, "_dsimusic"));
        File.WriteAllBytes(Path.Combine(other, "roms", "dsi_music.nds"), []);
        using var otherId = Identity.Pair(Path.Combine(other, "key", "pc.bin"), other, fixture: true);
        pair = File.ReadAllBytes(Path.Combine(other, "_dsimusic", "wifi", "pairing.dat"));
    }
    using var listener = new TcpListener(IPAddress.Loopback, 0);
    listener.Start(1);
    using var tcp = new TcpClient { NoDelay = true };
    await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var peer = await listener.AcceptTcpClientAsync();
    peer.NoDelay = true;
    listener.Stop();
    var stdout = Console.OpenStandardOutput();
    stdout.Write(BitConverter.GetBytes(pair.Length));
    stdout.Write(pair);
    if (args[0] != "page") stdout.Write(id.Beacon(IPAddress.Parse("192.168.1.3")));
    stdout.Flush();
    var channel = tcp.GetStream();
    _ = Task.Run(() => {
        var stdin = Console.OpenStandardInput();
        byte[] buffer = new byte[16384];
        int n;
        while ((n = stdin.Read(buffer)) > 0) { channel.Write(buffer, 0, n); }
        tcp.Client.Shutdown(SocketShutdown.Send);
    });
    _ = channel.CopyToAsync(stdout);
    using var tls = new SslStream(peer.GetStream());
    var wire = new Wire(tls, CancellationToken.None);
    try { await wire.Authenticate(id); }
    catch (Exception e) when (args[0] == "other" && e is IOException or System.Security.Authentication.AuthenticationException)
    {
        Console.Error.WriteLine("Unpaired certificate refused");
        return;
    }
    Check(args[0] != "other");
    Console.Error.WriteLine("TLS " + tls.NegotiatedCipherSuite + " + sign-in OK");
    if (args[0] == "page")
    {
        Check(await wire.Hello() is { Version: 1, Card: > 0, Counts: true });
        var data = new byte[70123];
        RandomNumberGenerator.Fill(data);
        const string path = "music/page.flac";
        var file = Path.Combine(dir, "page.bin");
        File.WriteAllBytes(file, data);
        await wire.Send(file, path, () => false, (_, _, _) => {});
        await wire.Receive(path, file + ".out", data.Length, () => false, (_, _, _) => {});
        Check(File.ReadAllBytes(file + ".out").SequenceEqual(data));
        await wire.Track(Op.Play, path);
        await wire.Control(Absolute.Volume, -12);
        Check(await wire.Info() is { Volume: -12, Title: "Fliptune" });
        await wire.Leave("resume=1\nat=6789\nlen=123\nsong=music/page.flac\n"u8.ToArray());
        var book = "#sync 1\n12345678\t곡\n"u8.ToArray();
        await wire.Book(book);
        Check((await wire.Book()).SequenceEqual(book));
        await wire.Heard("#heard 1 2026-12\n00000001\t3\t7\t120\t123\t0\tmusic/page.flac\tSong\tArtist\n"u8.ToArray());
        using var counts = new MemoryStream();
        Check(await wire.Fetch("_dsimusic/heard/2026-12.dat", counts, 65536, () => false, (_, _, _) => {}));
        Check(System.Text.Encoding.UTF8.GetString(counts.ToArray()).Contains("music/page.flac"));
        await SongTest(wire);
    }
    else await Session(wire, dir, args[0] == "cut");
}
finally { if (args[0] != "cut") Directory.Delete(dir, true); }
