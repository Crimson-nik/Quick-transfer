package app.quicktransfer.ui

import android.opengl.GLES30
import android.opengl.GLSurfaceView
import android.view.MotionEvent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

private const val MAX_WAVES = 6

private const val FIELD_GLSL = """#version 300 es
precision highp float;
uniform vec2 resolution;
uniform vec2 source;
uniform vec2 scale;
uniform mat2 rotation;
uniform float time;
uniform float reveal;
uniform float rays;
uniform float intensity;
uniform vec3 tint;
uniform int light;
uniform vec4 waves[$MAX_WAVES];
uniform int waveCount;

float bell(float x) { return exp(-x * x); }
float hash(float n) {
  vec3 v = fract(vec3(n) * vec3(.1031, .11369, .13787));
  v += dot(v, v.yzx + 19.19);
  return fract((v.x + v.y) * v.z);
}

float aperture(vec2 p) {
  float x = p.x * rays / (.52 * max(.45, 1. + 2.15 * p.y));
  x += .19 * sin(1.72 * x + 3.8) + .08 * sin(3.1 * x + .24 * time) - .16;
  float slit = floor(x + .5);
  float seed = hash(slit + 24.);
  float shift = .09 * sin(slit * 4.1 + time * .24) + .065 * sin(time * .51 + seed * 31.);
  float d = x - slit - shift;
  float shaft = bell(d / (.14 + .2 * seed)) + .29 * bell((d - .14) * 7.);
  float flutter = .7 + .30 * sin(time * .46 + seed * 47.);
  float edge = 1. - smoothstep(.3, .50, abs(x) / rays);
  float fringes = 1. - smoothstep(.31, .49, abs(x - slit));
  return shaft * flutter * (.58 + seed) * edge * fringes;
}

float illumination(vec2 p, float shafts) {
  float y = max(p.y, 0.);
  float a = bell(p.x / (.127 + .035 * y));
  float b = bell(p.x / (.249 + .105 * y));
  float c = bell(p.x / (.65 + .06 * y));
  float column = .71 * a * bell(y * 3.88) + .30 * b * bell(y * 1.83) + .088 * c * bell(y * 1.79);
  float plume = .24 * bell(p.x / (.056 + .108 * y)) * bell((y - .36) * 3.47);
  plume += .066 * bell(p.x / .19) * bell((y - .69) * 6.2);
  plume += .043 * bell(p.x / .08) * bell((y - .46) * 12.);
  float fan = bell(p.x / (.208 + .34 * y));
  float contrast = .33 - .17 * bell(p.x / (.060 + .14 * y));
  float streaks = (shafts - .19) * contrast * bell(y * 4.65) * fan;
  return max(0., column + plume + streaks) * smoothstep(-.2, .0, p.y) * (1. - smoothstep(.83, 1.1, y));
}

float opening(float y) {
  float delay = max(y, 0.) * .395;
  float elapsed = reveal * 1.6;
  float front = smoothstep(-.065, .57, elapsed - delay);
  float ignition = .21 * bell((elapsed - .12) / .12) * bell(y / .067);
  return mix(front + ignition, 1., smoothstep(.4, .625, elapsed)) * smoothstep(0., .075, reveal);
}
"""

private const val SCREEN_VERTEX = """#version 300 es
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
  gl_Position = vec4(p, 0., 1.);
}
"""

private const val BEAM_FRAGMENT = FIELD_GLSL + """
out vec4 fragColor;
void main() {
  vec2 point = vec2(gl_FragCoord.x, resolution.y - gl_FragCoord.y) / resolution.y;
  vec2 bend = vec2(0.);
  float pulse = 0.;
  for (int i = 0; i < waveCount; i++) {
    vec2 delta = point - waves[i].xy;
    float r = length(delta);
    float t = waves[i].z - r / 1.38;
    if (t < -.25 || t > .45) continue;
    float attenuation = exp(-1.75 * r);
    float strength = waves[i].w * attenuation;
    float phase = (t - .032) * 11.8;
    float bow = (1. - 1.18 * phase) * bell(phase) * smoothstep(0., .045, waves[i].z);
    bend += delta * (.0188 * strength * bow / max(r, .03));
    pulse += strength * attenuation * bell((t - .08) * 8.) * smoothstep(-.06, .04, t);
  }
  vec2 p = ((point - source - bend) * rotation) / scale;
  float beam = illumination(p, aperture(p));
  float energy = beam * opening(p.y) * intensity * (1. + .39 * pulse);
  float grain = fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) - .5;
  float y = max(0., p.y);
  float hot = bell(p.x / (.079 + .08 * y)) * (.147 + .30 * smoothstep(.79, 1.58, energy));
  float scatter = .056 * smoothstep(.025, .48, y) * bell(p.x / (.18 + .09 * y));
  vec3 chroma = tint * mix(tint, vec3(1.), .40 + .5 * smoothstep(.0, .75, energy));
  vec3 rgb = energy * mix(chroma, vec3(1.), .78 * hot + scatter);
  rgb.b += energy * .025 * (1. - tint.b) * (1. - smoothstep(.2, 1., energy));
  rgb = max(vec3(0.), rgb + grain * min(energy, .004));
  float alpha = max(max(rgb.r, rgb.g), rgb.b);
  if (light == 1) {
    alpha = min(.94, energy * .83);
    rgb = mix(tint, vec3(1.), hot * .68) * alpha;
  }
  fragColor = vec4(rgb, alpha);
}
"""

private const val DUST_VERTEX = FIELD_GLSL + """
uniform vec3 dustColor;
uniform float size;
uniform vec4 pointer;
uniform float clock;
out vec2 uv;
out vec4 ink;
out float focus;

void main() {
  float id = float(gl_InstanceID) + 1.;
  float phase = hash(id + 50231.) * 6.2831853;
  float depth = hash(id + 981.) * 2. - 1.;
  float z = depth * depth;
  float y = fract(hash(id * 1.21) + time * (.0019 + .0013 * depth)) * 1.24 - .12;
  float radius = sqrt(-2. * log(max(.00001, hash(id + 7777.))));
  float x = radius * cos(phase) * (.155 + .01 * y + .11 * z);
  x *= 1. - .37 * bell((y - .40) * 5.) * (1. - z);
  vec2 p = vec2(x, y);
  p.x += .018 * sin(16. * y + 6. * depth + .4 * time) * cos(39. * x + depth);
  p.y += .011 * cos(24. * x + .31 * time) * sin(43. * y + 7. * depth);
  vec2 drift = vec2(sin(time * .39 + y * 18. + phase), cos(time * .26 + x * 25. + phase));
  p += (.01 + .018 * z) * drift;
  vec2 point = source + rotation * (p * scale);
  float seed = hash(id + 2488.);
  float twinkle = .5 + .5 * sin(time * (1.2 + 2.1 * seed) + phase * 7.);
  vec2 offset = point - pointer.xy;
  float hover = .68 * pointer.w * (1. - smoothstep(.0, pointer.z, length(offset)));
  float flicker = .5 + .5 * sin(clock * (14. + seed * 22.) + phase);
  point += hover * (.038 * offset + .003 * vec2(sin(clock * 10. + phase), cos(clock * 7. + phase)));

  vec2 trail = vec2(.00048, .00041) * vec2(drift.x, sin(phase * 11.));
  vec2 velocity = vec2(0.);
  float flash = 0.;
  vec2 displacement = vec2(0.);
  for (int i = 0; i < waveCount; i++) {
    vec2 delta = point - waves[i].xy;
    float r = max(length(delta), .00001);
    float t = (waves[i].z - r / (1.38 + .26 * depth)) / .24;
    if (t <= 0. || t > 4.5) continue;
    vec2 dir = delta / r;
    float strength = waves[i].w * exp(-3.1 * r) * (.94 + .38 * depth + .2 * drift.y);
    float envelope = strength * exp(1. - t) * (1. - smoothstep(2.2, 4.5, t));
    displacement += dir * (.101 * t * envelope);
    velocity += dir * (.0046 * (1. - t) * envelope * smoothstep(.0, .08, t));
    flash += max(0., envelope * (1. - t)) * smoothstep(.0, .08, t);
  }
  point += displacement;
  trail += velocity;

  float shafts = aperture(p);
  float beam = illumination(p, shafts);
  float lit = (.34 + .66 * bell(p.x / (.17 + .25 * max(0., p.y)))) * (1. - smoothstep(.53, 1.03, p.y));
  float power = (.16 + 1.05 * beam + .64 * lit + shafts * .58) * smoothstep(-.095, .03, p.y)
              * (1. - smoothstep(.78, 1.03, p.y)) * bell((p.y - .36) * 1.6);
  power *= smoothstep(.0, .13, reveal * 1.6 - .43 * max(p.y, 0.) - .15 * seed);
  power *= (.09 + .41 * seed * seed + .52 * pow(seed, 16.)) * (.54 + .46 * twinkle);
  power *= .22 + .44 * smoothstep(.02, .24, p.y) + .49 * smoothstep(.5, .8, p.y);
  power *= .855 + .82 * shafts - .40 * bell(p.x / (.035 + .07 * p.y)) * bell(p.y * 3.);
  power *= 1. + .43 * bell((p.y - .21) * 6.) * bell((abs(p.x) - .13) * 12.);
  power *= intensity * (1. + 3.2 * hover * pow(flicker, 3.) + .12 * flash);
  float motion = smoothstep(.0008, .005, length(velocity));
  if (motion > 0.) {
    vec2 shifted = p + (displacement * rotation) / scale;
    float glint = illumination(shifted, aperture(shifted));
    power *= mix(1., .16 + .80 * smoothstep(.025, .73, glint), motion);
  }

  float blur = pow(z, 5.);
  float sharp = .00043 + .00079 * hash(id + 521.) + .0001 * seed;
  float width = size * (sharp + .0064 * blur);
  float sigma = max(.60 / resolution.y, width);
  float streak = length(trail);
  float major = sigma + streak;
  focus = 1. - blur;
  power *= (.88 / (1. + 6. * blur)) * min(1., width / sigma) * pow(sigma / major, .91);
  vec3 color = mix(tint, dustColor, .60 + .40 * seed);
  color = mix(color, vec3(1.), .49 * bell(p.x / .067) * smoothstep(.09, .32, p.y));
  color = mix(color, vec3(1.), min(.86, .32 * power + .35 * hover * flicker));
  if (light == 1) {
    color = mix(dustColor, vec3(1.), min(1., smoothstep(.26, .63, beam) + .35 * flicker * hover));
    power *= 1.38;
  }
  ink = vec4(color, power);

  vec2 along = streak > .0000001 ? trail / streak : vec2(1., 0.);
  vec2 across = vec2(-along.y, along.x);
  float extent = min(5., 3.4 + 6. * power);
  uv = (vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.) * extent;
  point += along * (uv.x * major) + across * (uv.y * sigma);
  gl_Position = vec4(point * vec2(2. * resolution.y / resolution.x, -2.) + vec2(-1., 1.), 0., 1.);
}
"""

private const val DUST_FRAGMENT = """#version 300 es
precision highp float;
in vec2 uv;
in vec4 ink;
in float focus;
uniform int light;
out vec4 fragColor;
void main() {
  float d = dot(uv, uv);
  float soft = .54 * (1. - smoothstep(.36, 1.7, d));
  float spot = mix(soft, exp(-.72 * d), focus);
  float energy = ink.a * (spot + .155 * exp(-.14 * d));
  vec3 color = light == 1 ? ink.rgb : mix(ink.rgb * ink.rgb, ink.rgb, spot);
  fragColor = vec4(color * min(1., energy), min(1., energy));
}
"""

private class ShaderProg(val id: Int) {
    val uResolution = GLES30.glGetUniformLocation(id, "resolution")
    val uSource = GLES30.glGetUniformLocation(id, "source")
    val uScale = GLES30.glGetUniformLocation(id, "scale")
    val uRotation = GLES30.glGetUniformLocation(id, "rotation")
    val uTime = GLES30.glGetUniformLocation(id, "time")
    val uReveal = GLES30.glGetUniformLocation(id, "reveal")
    val uRays = GLES30.glGetUniformLocation(id, "rays")
    val uIntensity = GLES30.glGetUniformLocation(id, "intensity")
    val uTint = GLES30.glGetUniformLocation(id, "tint")
    val uLight = GLES30.glGetUniformLocation(id, "light")
    val uWaveCount = GLES30.glGetUniformLocation(id, "waveCount")
    val uWaves = GLES30.glGetUniformLocation(id, "waves")
    val uDustColor = GLES30.glGetUniformLocation(id, "dustColor")
    val uSize = GLES30.glGetUniformLocation(id, "size")
    val uPointer = GLES30.glGetUniformLocation(id, "pointer")
    val uClock = GLES30.glGetUniformLocation(id, "clock")
}

private fun allocFloats(size: Int): FloatBuffer =
    ByteBuffer.allocateDirect(size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer()

private fun compileShader(type: Int, src: String): Int {
    val shader = GLES30.glCreateShader(type)
    if (shader == 0) return 0
    GLES30.glShaderSource(shader, src)
    GLES30.glCompileShader(shader)
    val ok = IntArray(1)
    GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, ok, 0)
    if (ok[0] == 0) {
        GLES30.glDeleteShader(shader)
        return 0
    }
    return shader
}

private fun linkProgram(vertSrc: String, fragSrc: String): ShaderProg? {
    val vs = compileShader(GLES30.GL_VERTEX_SHADER, vertSrc)
    val fs = compileShader(GLES30.GL_FRAGMENT_SHADER, fragSrc)
    if (vs == 0 || fs == 0) {
        if (vs != 0) GLES30.glDeleteShader(vs)
        if (fs != 0) GLES30.glDeleteShader(fs)
        return null
    }
    val prog = GLES30.glCreateProgram()
    GLES30.glAttachShader(prog, vs)
    GLES30.glAttachShader(prog, fs)
    GLES30.glLinkProgram(prog)
    GLES30.glDeleteShader(vs)
    GLES30.glDeleteShader(fs)
    val ok = IntArray(1)
    GLES30.glGetProgramiv(prog, GLES30.GL_LINK_STATUS, ok, 0)
    if (ok[0] == 0) {
        GLES30.glDeleteProgram(prog)
        return null
    }
    return ShaderProg(prog)
}

private class ParticleRaysRenderer : GLSurfaceView.Renderer {
    @Volatile var bgColor: Color = Color(0xFF0B1120)
    @Volatile var rayColor: Color = Color(0xFF4CC3FF)
    @Volatile var dustColor: Color = Color(0xFF8DD8FF)
    @Volatile var isLightMode: Boolean = false
    @Volatile var particleCount: Int = 6000

    private var beam: ShaderProg? = null
    private var dust: ShaderProg? = null
    private var viewW = 1
    private var viewH = 1
    private var lastNs = 0L
    private var time = 0f
    private var clock = 0f
    private var reveal = 0f

    private val lock = Any()
    private val waves = FloatArray(MAX_WAVES * 4)
    private var waveCount = 0
    private var pointerX = 0f
    private var pointerY = 0f
    private var targetX = 0f
    private var targetY = 0f
    private var pointerActive = false
    private var pointerStrength = 0f

    private val rotBuf = allocFloats(4)
    private val wavesBuf = allocFloats(MAX_WAVES * 4)
    private val tintBuf = allocFloats(3)
    private val dustBuf = allocFloats(3)

    fun onTouch(action: Int, x: Float, y: Float) {
        synchronized(lock) {
            val aspect = viewW.toFloat() / max(1, viewH).toFloat()
            val nx = (x / max(1, viewW)).coerceIn(0f, 1f)
            val ny = (y / max(1, viewH)).coerceIn(0f, 1f)
            when (action) {
                MotionEvent.ACTION_DOWN -> {
                    pointerX = nx
                    pointerY = ny
                    targetX = nx
                    targetY = ny
                    pointerActive = true
                    pushRipple(nx * aspect, ny, 1f)
                }
                MotionEvent.ACTION_MOVE -> {
                    targetX = nx
                    targetY = ny
                    pointerActive = true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    pointerActive = false
                }
            }
        }
    }

    private fun pushRipple(x: Float, y: Float, strength: Float) {
        if (waveCount == MAX_WAVES) {
            System.arraycopy(waves, 4, waves, 0, (MAX_WAVES - 1) * 4)
            waveCount--
        }
        val base = waveCount * 4
        waves[base] = x
        waves[base + 1] = y
        waves[base + 2] = 0f
        waves[base + 3] = strength
        waveCount++
    }

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
        beam = linkProgram(SCREEN_VERTEX, BEAM_FRAGMENT)
        dust = linkProgram(DUST_VERTEX, DUST_FRAGMENT)
        lastNs = System.nanoTime()
        reveal = 0f
        GLES30.glDisable(GLES30.GL_DEPTH_TEST)
        GLES30.glDisable(GLES30.GL_CULL_FACE)
    }

    override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
        viewW = max(1, width)
        viewH = max(1, height)
        GLES30.glViewport(0, 0, viewW, viewH)
    }

    override fun onDrawFrame(gl: GL10?) {
        val bg = bgColor
        GLES30.glClearColor(bg.red, bg.green, bg.blue, 1f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)

        val b = beam ?: return
        val now = System.nanoTime()
        val dt = ((now - lastNs) / 1_000_000_000f).coerceIn(0f, 0.05f)
        lastNs = now

        val aspect = viewW.toFloat() / max(1, viewH).toFloat()
        val widthScale = min(1f, max(0.46f, aspect))
        val angle = 0f
        val sn = sin(angle)
        val cs = cos(angle)
        rotBuf.put(0, cs).put(1, -sn).put(2, sn).put(3, cs)

        var wc: Int
        var px: Float
        var py: Float
        var ps: Float
        synchronized(lock) {
            clock += dt
            time += dt
            val follow = 1f - exp(-dt * 22f)
            pointerX += (targetX - pointerX) * follow
            pointerY += (targetY - pointerY) * follow
            val targetS = if (pointerActive) 1f else 0f
            pointerStrength += (targetS - pointerStrength) * (1f - exp(-dt * if (pointerActive) 18f else 10f))
            for (i in 0 until waveCount) {
                waves[i * 4 + 2] += dt
            }
            while (waveCount > 0 && waves[2] > 2.2f) {
                System.arraycopy(waves, 4, waves, 0, (waveCount - 1) * 4)
                waveCount--
            }
            val prev = reveal
            reveal = min(1f, reveal + dt / 1.6f)
            if (prev < 0.46f && reveal >= 0.46f) {
                pushRipple(0.5f * aspect + sn * 0.075f, cs * 0.075f, 1f)
            }
            wc = waveCount
            wavesBuf.position(0)
            wavesBuf.put(waves, 0, MAX_WAVES * 4)
            wavesBuf.position(0)
            px = pointerX
            py = pointerY
            ps = pointerStrength
        }

        val rc = rayColor
        val dc = dustColor
        tintBuf.put(0, rc.red).put(1, rc.green).put(2, rc.blue)
        dustBuf.put(0, dc.red).put(1, dc.green).put(2, dc.blue)
        val lightInt = if (isLightMode) 1 else 0

        fun bindCommon(prog: ShaderProg) {
            GLES30.glUseProgram(prog.id)
            GLES30.glUniform2f(prog.uResolution, viewW.toFloat(), viewH.toFloat())
            GLES30.glUniform2f(prog.uSource, 0.5f * aspect, 0f)
            GLES30.glUniform2f(prog.uScale, widthScale, 1f)
            rotBuf.position(0)
            GLES30.glUniformMatrix2fv(prog.uRotation, 1, false, rotBuf)
            GLES30.glUniform1f(prog.uTime, time)
            GLES30.glUniform1f(prog.uReveal, reveal)
            GLES30.glUniform1f(prog.uRays, 12f)
            GLES30.glUniform1f(prog.uIntensity, 1f)
            tintBuf.position(0)
            GLES30.glUniform3fv(prog.uTint, 1, tintBuf)
            GLES30.glUniform1i(prog.uLight, lightInt)
            GLES30.glUniform1i(prog.uWaveCount, wc)
            if (wc > 0) {
                wavesBuf.position(0)
                GLES30.glUniform4fv(prog.uWaves, wc, wavesBuf)
            }
        }

        GLES30.glEnable(GLES30.GL_BLEND)
        GLES30.glBlendFunc(GLES30.GL_ONE, if (isLightMode) GLES30.GL_ONE_MINUS_SRC_ALPHA else GLES30.GL_ONE)
        bindCommon(b)
        GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)

        val d = dust
        val pCount = particleCount.coerceIn(0, 30000)
        if (d != null && pCount > 0) {
            bindCommon(d)
            dustBuf.position(0)
            GLES30.glUniform3fv(d.uDustColor, 1, dustBuf)
            GLES30.glUniform1f(d.uSize, 1f)
            GLES30.glUniform1f(d.uClock, clock)
            GLES30.glUniform4f(d.uPointer, px * aspect, py, max(0.0001f, 0.16f * min(1f, aspect)), ps)
            GLES30.glDrawArraysInstanced(GLES30.GL_TRIANGLE_STRIP, 0, 4, pCount)
        }
    }
}

/**
 * Exact OpenGL ES 3.00 (#version 300 es) live ParticleRays shader view for Android.
 * Automatically pauses/resumes with the Android Activity lifecycle so it uses zero GPU in background.
 */
@Composable
fun ParticleRaysBackdrop(
    bgColor: Color,
    rayColor: Color,
    dustColor: Color,
    isLightMode: Boolean,
    particleCount: Int,
    modifier: Modifier = Modifier,
) {
    val renderer = remember { ParticleRaysRenderer() }
    renderer.bgColor = bgColor
    renderer.rayColor = rayColor
    renderer.dustColor = dustColor
    renderer.isLightMode = isLightMode
    renderer.particleCount = particleCount

    val lifecycleOwner = LocalLifecycleOwner.current
    val glViewHolder = remember { mutableListOf<GLSurfaceView>() }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            val v = glViewHolder.firstOrNull() ?: return@LifecycleEventObserver
            when (event) {
                Lifecycle.Event.ON_RESUME -> runCatching { v.onResume() }
                Lifecycle.Event.ON_PAUSE -> runCatching { v.onPause() }
                else -> {}
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            GLSurfaceView(ctx).apply {
                setEGLContextClientVersion(3)
                setEGLConfigChooser(8, 8, 8, 8, 0, 0)
                setRenderer(renderer)
                renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
                setOnTouchListener { _, ev ->
                    renderer.onTouch(ev.actionMasked, ev.x, ev.y)
                    false
                }
                glViewHolder.clear()
                glViewHolder.add(this)
            }
        },
    )
}
