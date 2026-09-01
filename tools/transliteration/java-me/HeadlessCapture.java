/*
 * HeadlessCapture -- a headless capture frontend for FreeJ2ME-Plus, for Gothic 3.
 *
 * This is NOT part of FreeJ2ME. It is a thin driver that uses the emulator's own
 * public API (org.recompile.mobile.Mobile / MobilePlatform) in place of the AWT
 * frontend, so that frames can be captured without an X display.
 *
 * It does not modify emulator behaviour: it sets the same Mobile.* switches the
 * AWT/Libretro frontends set, installs a painter that copies the front buffer,
 * and injects MIDP key codes through MobilePlatform.keyPressed/keyReleased.
 *
 * Gothic 3: The Beginning is a pure 2D LCDUI/Nokia-UI MIDlet (`HG` MIDlet,
 * `c extends FullCanvas`). There is no M3G/3D. So this driver is a strict subset
 * of stalker-mobile's: it keeps the game-agnostic determinism machinery (the
 * painter frame-gate, the substituted clock, deterministic input dispatch) and
 * drops stalker's 3D debug modes and its game-specific state reflection.
 *
 * ---------------------------------------------------------------------------
 * The route script format (shared with the Rust port)
 * ---------------------------------------------------------------------------
 *
 * One command per line; `#` starts a comment. Every command accepts trailing
 * `key=value` tokens, and **any key this driver does not know is ignored**. That
 * is deliberate: the same file is read by three consumers -- this driver,
 * `gothic-linux --script`, and `tools/transliteration/compare_java_me_frames.py`
 * -- and each takes the tokens it needs.
 *
 *   wait <ms>                 sleep; `frames=<n>` is the port's unit
 *   tap <KEY> [hold] [settle] press, hold ms, release, settle ms
 *   hold <KEY> [ms]           press and leave pressed
 *   release <KEY> [ms]        release
 *   sync-cycle x y w h max    phase-lock a cyclic framebuffer region
 *                             (`step_ms=<n>`, default 110)
 *   shot <label> [k=v ...]    write <label>.png
 *   fps <n>                   enter deterministic frame-stepping (game clock is
 *                             substituted; paints are gated one at a time)
 *   echo <text>
 *
 * Durations are milliseconds here because the emulator is normally paced by wall
 * clock. The port reads `frames=`/`settle_frames=` instead. After an `fps`
 * directive a route may opt into `java_frames=` (and `java_settle_frames=` for a
 * tap's released half): the driver then gates those paints and advances the
 * substituted game clock by the command's exact millisecond budget. This still
 * sends ordinary key events; it makes both update count and elapsed game time
 * independent of host speed.
 */

import org.recompile.mobile.Mobile;
import org.recompile.mobile.MobilePlatform;
import org.recompile.mobile.MIDletEnhancements;
import org.recompile.mobile.PlatformImage;

import javax.imageio.ImageIO;
import javax.microedition.lcdui.Display;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class HeadlessCapture
{
	static MobilePlatform platform;
	static File outDir;
	static volatile long frameCount = 0;
	static final Object FRAME_GATE = new Object();
	static volatile boolean frameStepping = false;
	static long permittedThroughFrame = Long.MAX_VALUE;
	static long startedAtMillis = 0;
	static PrintWriter shotLog;
	static final Map<String, Integer> KEYS = new HashMap<String, Integer>();

	static
	{
		/* Nokia / MIDP key codes as FreeJ2ME's Mobile class defines them; these are
		 * the exact codes the port's gothic-me::canvas KEY_* constants use too. */
		KEYS.put("UP", -1);
		KEYS.put("DOWN", -2);
		KEYS.put("LEFT", -3);
		KEYS.put("RIGHT", -4);
		KEYS.put("FIRE", -5);
		KEYS.put("SOFT1", -6);
		KEYS.put("SOFT2", -7);
		KEYS.put("SEND", -10);
		KEYS.put("END", -11);
		KEYS.put("STAR", 42);
		KEYS.put("POUND", 35);
		for (int i = 0; i <= 9; i++) { KEYS.put("NUM" + i, 48 + i); }
	}

	public static void main(String[] args) throws Exception
	{
		String jar = null, script = null, out = null;
		int w = 240, h = 320;
		int logLevel = 3;
		int backlight = 0;

		for (int i = 0; i < args.length; i++)
		{
			if (args[i].equals("--jar")) { jar = args[++i]; }
			else if (args[i].equals("--width")) { w = Integer.parseInt(args[++i]); }
			else if (args[i].equals("--height")) { h = Integer.parseInt(args[++i]); }
			else if (args[i].equals("--out")) { out = args[++i]; }
			else if (args[i].equals("--script")) { script = args[++i]; }
			else if (args[i].equals("--log")) { logLevel = Integer.parseInt(args[++i]); }
			else if (args[i].equals("--backlight")) { backlight = Integer.parseInt(args[++i]); }
			else { throw new IllegalArgumentException("unknown arg " + args[i]); }
		}
		if (jar == null || out == null || script == null)
		{
			System.err.println("usage: HeadlessCapture --jar F --out DIR --script F [--width W --height H --log N]");
			System.exit(2);
		}

		outDir = new File(out);
		outDir.mkdirs();
		shotLog = new PrintWriter(new File(outDir, "shots.tsv"), "UTF-8");
		shotLog.println("label\tframes\telapsed_ms");

		Mobile.clearOldLog();
		Mobile.minLogLevel = (byte) logLevel;
		Mobile.sound = false;                 /* no audio device in this sandbox */
		/* The capture wrapper stages one hash-pinned physical font. Logical AWT
		 * fonts otherwise depend on the host JDK/fontconfig and can change every
		 * text pixel while the game, emulator, routes, and JAR stay identical. */
		Mobile.useCustomTextFont = true;
		Mobile.lcdWidth = w;
		Mobile.lcdHeight = h;
		Mobile.limitFPS = 0;                  /* run free; the script paces by wall clock */
		/*
		 * Mobile.maskIndex defaults to 1 (a green "LCD backlight" tint) in the raw
		 * static initialiser, and PlatformGraphics.flushGraphics ANDs
		 * lcdMaskColors[maskIndex] into every blitted pixel. The AWT/Libretro
		 * frontends never see that default because Config seeds "backlightcolor" =
		 * "Disabled" (index 0). This driver does not use Config, so it must set the
		 * same thing explicitly or every capture comes out green.
		 */
		Mobile.maskIndex = backlight;
		Mobile.renderLCDMask = backlight != 0;

		platform = new MobilePlatform(w, h);
		Mobile.setPlatform(platform, new Runnable() { public void run() { } });

		Mobile.getPlatform().setPainter(new Runnable()
		{
			public void run()
			{
				synchronized (FRAME_GATE)
				{
					frameCount++;
					FRAME_GATE.notifyAll();
					while (frameStepping && frameCount >= permittedThroughFrame)
					{
						try { FRAME_GATE.wait(); }
						catch (InterruptedException e) { Thread.currentThread().interrupt(); return; }
					}
				}
			}
		});

		String url = new File(jar).getAbsoluteFile().toURI().toString();
		System.out.println("[drv] loading " + url);
		if (!platform.load(url))
		{
			System.out.println("[drv] LOAD FAILED");
			System.exit(1);
		}
		System.out.println("[drv] loaded; suite=" + platform.loader.suitename + " vendor=" + platform.loader.vendorname);

		startedAtMillis = System.currentTimeMillis();

		/* runJar() blocks inside MIDlet startApp for some MIDlets, so run it on its own thread. */
		Thread midletThread = new Thread(new Runnable()
		{
			public void run()
			{
				try { platform.runJar(); }
				catch (Throwable t) { System.out.println("[drv] runJar threw: " + t); t.printStackTrace(); }
			}
		}, "midlet-main");
		midletThread.setDaemon(true);
		midletThread.start();

		try { runScript(script); }
		catch (Throwable t)
		{
			System.err.println("[drv] route failed: " + t);
			t.printStackTrace();
			shotLog.flush();
			System.err.flush();
			Runtime.getRuntime().halt(1);
		}

		shotLog.flush();
		shotLog.close();
		System.out.println("[drv] done; frames=" + frameCount);
		System.out.flush();
		Runtime.getRuntime().halt(0);
	}

	/** A parsed command: the verb, its positional arguments, and its `k=v` tokens. */
	static final class Command
	{
		String verb;
		final List<String> positional = new ArrayList<String>();
		final Map<String, String> named = new HashMap<String, String>();

		/** A named token, else the positional at `index`, else `fallback`. */
		long millis(String key, int index, long fallback)
		{
			if (named.containsKey(key)) { return Long.parseLong(named.get(key)); }
			if (positional.size() > index) { return Long.parseLong(positional.get(index)); }
			return fallback;
		}
	}

	static Command parse(String line)
	{
		Command command = new Command();
		String[] tokens = line.split("\\s+");
		command.verb = tokens[0];
		for (int i = 1; i < tokens.length; i++)
		{
			int equals = tokens[i].indexOf('=');
			/*
			 * A `k=v` token is metadata for one of the three consumers. Keys this
			 * driver does not know -- `frames=`, `layer=`, `port=` -- are kept in the
			 * map and simply never read, rather than rejected: the format is shared,
			 * and a route file must not have to be split per consumer.
			 */
			if (equals > 0) { command.named.put(tokens[i].substring(0, equals), tokens[i].substring(equals + 1)); }
			else { command.positional.add(tokens[i]); }
		}
		return command;
	}

	static void enableFrameStepping() throws Exception
	{
		MIDletEnhancements.enableDeterministicClock();
		Display.setDeterministicInputDispatch(true);
		Mobile.limitFPS = 0;
		synchronized (FRAME_GATE)
		{
			frameStepping = true;
			permittedThroughFrame = frameCount;
			long target = frameCount + 1;
			long deadline = System.currentTimeMillis() + 30000;
			while (frameCount < target)
			{
				long remaining = deadline - System.currentTimeMillis();
				if (remaining <= 0) { throw new IllegalStateException("timed out establishing frame gate"); }
				FRAME_GATE.wait(Math.min(remaining, 100));
			}
		}
	}

	static void stepFrames(long count, long millis) throws Exception
	{
		if (count < 0) { throw new IllegalArgumentException("frame count must be non-negative"); }
		if (count == 0)
		{
			MIDletEnhancements.advanceDeterministicClock(millis);
			return;
		}
		long share = millis / count;
		for (long index = 0; index < count; index++)
		{
			long step = index + 1 == count ? millis - share * (count - 1) : share;
			MIDletEnhancements.advanceDeterministicClock(step);
			synchronized (FRAME_GATE)
			{
				long target = frameCount + 1;
				permittedThroughFrame = target;
				FRAME_GATE.notifyAll();
				long deadline = System.currentTimeMillis() + 30000;
				while (frameCount < target)
				{
					long remaining = deadline - System.currentTimeMillis();
					if (remaining <= 0) { throw new IllegalStateException("timed out stepping a Java frame"); }
					FRAME_GATE.wait(Math.min(remaining, 100));
				}
			}
		}
	}

	/** FNV-1a over one ARGB framebuffer rectangle. This observes animation phase
	 * without reflecting game fields or excluding the region from comparison. */
	static long regionFingerprint(int x, int y, int width, int height)
	{
		BufferedImage image = platform.getLcdFrontbuffer().getCanvas();
		if (width <= 0 || height <= 0 || x < 0 || y < 0
			|| x + width > image.getWidth() || y + height > image.getHeight())
		{
			throw new IllegalArgumentException("sync-cycle region is outside the framebuffer");
		}
		long hash = 0xcbf29ce484222325L;
		for (int row = y; row < y + height; row++)
		{
			for (int column = x; column < x + width; column++)
			{
				int pixel = image.getRGB(column, row);
				for (int shift = 24; shift >= 0; shift -= 8)
				{
					hash ^= (pixel >>> shift) & 0xFF;
					hash *= 0x100000001b3L;
				}
			}
		}
		return hash;
	}

	static void syncCycle(Command command) throws Exception
	{
		if (!frameStepping) { throw new IllegalStateException("sync-cycle requires fps first"); }
		if (command.positional.size() < 5)
		{
			throw new IllegalArgumentException("sync-cycle needs x y width height max_frames");
		}
		int x = Integer.parseInt(command.positional.get(0));
		int y = Integer.parseInt(command.positional.get(1));
		int width = Integer.parseInt(command.positional.get(2));
		int height = Integer.parseInt(command.positional.get(3));
		int maxFrames = Integer.parseInt(command.positional.get(4));
		long stepMillis = command.named.containsKey("step_ms")
			? Long.parseLong(command.named.get("step_ms")) : 110L;
		Map<Long, Integer> seen = new HashMap<Long, Integer>();
		List<Long> sequence = new ArrayList<Long>();
		for (int frame = 0; frame <= maxFrames; frame++)
		{
			long fingerprint = regionFingerprint(x, y, width, height);
			/* An animation cel is normally held across several loop frames. Adjacent
			 * duplicates are a hold, not a completed cycle. */
			if (!sequence.isEmpty() && sequence.get(sequence.size() - 1).longValue() == fingerprint)
			{
				stepFrames(1, stepMillis);
				continue;
			}
			Integer cycleStart = seen.get(fingerprint);
			if (cycleStart != null)
			{
				long target = sequence.get(cycleStart.intValue());
				for (int index = cycleStart.intValue() + 1; index < sequence.size(); index++)
				{
					long candidate = sequence.get(index);
					if (Long.compareUnsigned(candidate, target) < 0) { target = candidate; }
				}
				if (fingerprint == target) { return; }
				for (int index = 0; index < maxFrames; index++)
				{
					stepFrames(1, stepMillis);
					if (regionFingerprint(x, y, width, height) == target) { return; }
				}
				throw new IllegalStateException("sync-cycle could not return to its selected phase");
			}
			seen.put(fingerprint, Integer.valueOf(sequence.size()));
			sequence.add(Long.valueOf(fingerprint));
			stepFrames(1, stepMillis);
		}
		throw new IllegalStateException("sync-cycle region did not repeat within " + maxFrames + " frames");
	}

	/** Wait by gated reference paints when requested, otherwise by wall-clock time. */
	static void waitFor(Command command, String frameKey, String millisKey,
		int millisIndex, long fallbackMillis) throws Exception
	{
		if (!command.named.containsKey(frameKey))
		{
			Thread.sleep(command.millis(millisKey, millisIndex, fallbackMillis));
			return;
		}
		long count = Long.parseLong(command.named.get(frameKey));
		if (count < 0) { throw new IllegalArgumentException(frameKey + " must be non-negative"); }
		if (frameStepping)
		{
			long budget = command.named.containsKey("java_ms")
				? Long.parseLong(command.named.get("java_ms"))
				: command.millis(millisKey, millisIndex, fallbackMillis);
			stepFrames(count, budget);
			return;
		}
		long target = frameCount + count;
		long deadline = System.currentTimeMillis() + 30000;
		while (frameCount < target)
		{
			if (System.currentTimeMillis() >= deadline)
			{
				throw new IllegalStateException("timed out waiting for " + count + " Java frames");
			}
			Thread.sleep(1);
		}
	}

	/** Deliver the input callback through Display, at this exact route boundary. */
	static void dispatchQueuedInputs() throws Exception
	{
		if (frameStepping)
		{
			if (Mobile.getDisplay() == null) { throw new IllegalStateException("Display is not initialized"); }
			Mobile.getDisplay().processInputEventsNow();
		}
	}

	static void runScript(String path) throws Exception
	{
		List<String> lines = new ArrayList<String>();
		BufferedReader r = new BufferedReader(new FileReader(path));
		String l;
		while ((l = r.readLine()) != null) { lines.add(l); }
		r.close();

		for (String raw : lines)
		{
			String line = raw.trim();
			if (line.isEmpty() || line.startsWith("#")) { continue; }

			if (line.startsWith("echo"))
			{
				System.out.println("[drv] " + line.substring(4).trim() + "  (frames=" + frameCount + ")");
				continue;
			}

			Command command = parse(line);
			String verb = command.verb;

			if (verb.equals("wait"))
			{
				waitFor(command, "java_frames", "ms", 0, 0);
			}
			else if (verb.equals("fps"))
			{
				int fps = Integer.parseInt(command.positional.get(0));
				if (fps <= 0) { throw new IllegalArgumentException("fps must be positive"); }
				enableFrameStepping();
			}
			else if (verb.equals("shot"))
			{
				shot(command.positional.get(0));
			}
			else if (verb.equals("sync-cycle"))
			{
				syncCycle(command);
			}
			else if (verb.equals("tap"))
			{
				int k = key(command.positional.get(0));
				MobilePlatform.keyPressed(k);
				dispatchQueuedInputs();
				waitFor(command, "java_frames", "ms", 1, 60);
				MobilePlatform.keyReleased(k);
				dispatchQueuedInputs();
				waitFor(command, "java_settle_frames", "settle", 2, 200);
			}
			else if (verb.equals("hold") || verb.equals("down"))
			{
				int k = key(command.positional.get(0));
				MobilePlatform.keyPressed(k);
				dispatchQueuedInputs();
				waitFor(command, "java_frames", "ms", 1, 0);
			}
			else if (verb.equals("release") || verb.equals("up"))
			{
				int k = key(command.positional.get(0));
				MobilePlatform.keyReleased(k);
				dispatchQueuedInputs();
				waitFor(command, "java_frames", "ms", 1, 0);
			}
			else { throw new IllegalArgumentException("bad script cmd: " + line); }
		}
	}

	static int key(String name)
	{
		Integer k = KEYS.get(name.toUpperCase());
		if (k == null) { throw new IllegalArgumentException("unknown key " + name); }
		return k;
	}

	static void shot(String name) throws Exception
	{
		PlatformImage img = platform.getLcdFrontbuffer();
		BufferedImage src = img.getCanvas();
		/* Copy so a concurrent MIDlet flush cannot tear the file we write. */
		BufferedImage copy = new BufferedImage(src.getWidth(), src.getHeight(), BufferedImage.TYPE_INT_RGB);
		copy.getGraphics().drawImage(src, 0, 0, null);
		File f = new File(outDir, name + ".png");
		ImageIO.write(copy, "png", f);
		long elapsed = System.currentTimeMillis() - startedAtMillis;
		shotLog.println(name + "\t" + frameCount + "\t" + elapsed);
		shotLog.flush();
		System.out.println("[drv] shot " + f.getName() + " " + src.getWidth() + "x" + src.getHeight()
			+ " frames=" + frameCount + " elapsed=" + elapsed + "ms");
	}
}
