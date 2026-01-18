// ============================================================================
// ParticleSystem.kt - System cząsteczek dla efektów wizualnych gestów
// ============================================================================
//
// Ten plik implementuje prosty system cząsteczek do efektów przy swipe.
// Cząsteczki pojawiają się wzdłuż gestu i zanikają z czasem.
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.graphics.*
import android.util.AttributeSet
import android.view.Choreographer
import android.view.View
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * # Fizyka Ruchu Cząsteczek
 *
 * ## Podstawowe równania kinematyki
 *
 * Dla cząsteczki poruszającej się z przyspieszeniem:
 *
 * ### Prędkość jako funkcja czasu:
 * $$v(t) = v_0 + a \cdot t$$
 *
 * Gdzie:
 * - $v(t)$ — prędkość w chwili $t$
 * - $v_0$ — prędkość początkowa (losowa dla każdej cząsteczki)
 * - $a$ — przyspieszenie (grawitacja, opór powietrza)
 * - $t$ — czas od powstania cząsteczki
 *
 * ### Pozycja jako funkcja czasu:
 * $$x(t) = x_0 + v_0 \cdot t + \frac{1}{2} a \cdot t^2$$
 *
 * Gdzie:
 * - $x(t)$ — pozycja w chwili $t$
 * - $x_0$ — pozycja początkowa (miejsce dotknięcia)
 *
 * ## Wektor prędkości początkowej
 *
 * Generujemy losowy kierunek i prędkość:
 * $$v_0 = \|v\| \cdot (\cos\theta, \sin\theta)$$
 *
 * Gdzie:
 * - $\|v\|$ — losowa wielkość prędkości
 * - $\theta$ — losowy kąt w radianach [0, 2π]
 *
 * ## Alpha (przezroczystość) jako funkcja czasu:
 *
 * Liniowe zanikanie:
 * $$\alpha(t) = 1 - \frac{t}{T_{life}}$$
 *
 * Gdzie $T_{life}$ to czas życia cząsteczki.
 *
 * ## Implementacja dyskretna (per frame):
 *
 * ```
 * dt = 1/60 (dla 60 FPS)
 * vx += ax * dt
 * vy += ay * dt
 * x += vx * dt
 * y += vy * dt
 * alpha -= dt / lifespan
 * ```
 */
data class Particle(
    /** Pozycja X */
    var x: Float,
    /** Pozycja Y */
    var y: Float,
    /** Prędkość X (piksele/sekundę) */
    var vx: Float,
    /** Prędkość Y (piksele/sekundę) */
    var vy: Float,
    /** Przyspieszenie X */
    var ax: Float = 0f,
    /** Przyspieszenie Y (grawitacja) */
    var ay: Float = 50f, // Lekka grawitacja w dół
    /** Alpha (przezroczystość) 0.0 - 1.0 */
    var alpha: Float = 1f,
    /** Rozmiar cząsteczki */
    var size: Float = 8f,
    /** Czas życia w sekundach */
    var lifespan: Float = 1f,
    /** Czas od utworzenia */
    var age: Float = 0f,
    /** Kolor cząsteczki */
    var color: Int = Color.WHITE,
    /** Czy cząsteczka żyje */
    var isAlive: Boolean = true
)

/**
 * Widok systemu cząsteczek.
 *
 * ## Użycie:
 *
 * ```kotlin
 * // W onTouchEvent:
 * particleView.emit(event.x, event.y, 5) // 5 cząsteczek
 *
 * // System automatycznie animuje i rysuje cząsteczki
 * ```
 */
class ParticleSystemView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    companion object {
        const val MAX_PARTICLES = 500
        const val DEFAULT_LIFESPAN = 0.8f // sekundy
        const val DEFAULT_SPEED_MIN = 30f // piksele/s
        const val DEFAULT_SPEED_MAX = 120f // piksele/s
    }

    // ========================================================================
    // Configuration
    // ========================================================================

    /** Kolor cząsteczek */
    var particleColor: Int = 0xFFFF5722.toInt()

    /** Minimalny rozmiar cząsteczki */
    var minSize: Float = 4f

    /** Maksymalny rozmiar cząsteczki */
    var maxSize: Float = 12f

    /** Czas życia cząsteczki (sekundy) */
    var lifespan: Float = DEFAULT_LIFESPAN

    /** Minimalna prędkość początkowa */
    var speedMin: Float = DEFAULT_SPEED_MIN

    /** Maksymalna prędkość początkowa */
    var speedMax: Float = DEFAULT_SPEED_MAX

    /** Grawitacja (przyspieszenie Y) */
    var gravity: Float = 100f

    /** Opór powietrza (mnoży prędkość co frame) */
    var drag: Float = 0.98f

    // ========================================================================
    // Particle pool
    // ========================================================================

    private val particles = mutableListOf<Particle>()
    private val particlePool = mutableListOf<Particle>()
    private var lastFrameTime = System.nanoTime()

    // ========================================================================
    // Paint
    // ========================================================================

    private val paint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.FILL
    }

    // ========================================================================
    // Animation loop
    // ========================================================================

    private val choreographerCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            update()
            if (particles.isNotEmpty()) {
                Choreographer.getInstance().postFrameCallback(this)
            }
        }
    }

    private var isAnimating = false

    // ========================================================================
    // Public API
    // ========================================================================

    /**
     * Emituje cząsteczki w podanym punkcie.
     *
     * @param x Pozycja X
     * @param y Pozycja Y
     * @param count Liczba cząsteczek do wyemitowania
     */
    fun emit(x: Float, y: Float, count: Int = 3) {
        repeat(count) {
            emitSingleParticle(x, y)
        }
        ensureAnimating()
    }

    /**
     * Emituje cząsteczki wzdłuż linii (dla ACTION_MOVE).
     *
     * @param x1 Punkt początkowy X
     * @param y1 Punkt początkowy Y
     * @param x2 Punkt końcowy X
     * @param y2 Punkt końcowy Y
     * @param density Liczba cząsteczek na 100 pikseli
     */
    fun emitAlongLine(x1: Float, y1: Float, x2: Float, y2: Float, density: Float = 5f) {
        val dx = x2 - x1
        val dy = y2 - y1
        val distance = kotlin.math.sqrt(dx * dx + dy * dy)
        val particleCount = (distance / 100f * density).toInt().coerceIn(1, 20)

        for (i in 0 until particleCount) {
            val t = i.toFloat() / particleCount
            val x = x1 + dx * t + Random.nextFloat() * 10 - 5
            val y = y1 + dy * t + Random.nextFloat() * 10 - 5
            emitSingleParticle(x, y)
        }
        ensureAnimating()
    }

    /**
     * Czyści wszystkie cząsteczki.
     */
    fun clear() {
        particles.forEach { recycleParticle(it) }
        particles.clear()
        invalidate()
    }

    /**
     * Zwraca liczbę aktywnych cząsteczek.
     */
    fun activeCount(): Int = particles.size

    // ========================================================================
    // Private methods
    // ========================================================================

    /**
     * Emituje pojedynczą cząsteczkę.
     */
    private fun emitSingleParticle(x: Float, y: Float) {
        if (particles.size >= MAX_PARTICLES) {
            // Usuń najstarszą cząsteczkę
            particles.removeFirstOrNull()?.let { recycleParticle(it) }
        }

        val particle = obtainParticle()

        // Pozycja początkowa
        particle.x = x
        particle.y = y

        // Losowy wektor prędkości: v = |v| * (cos θ, sin θ)
        val angle = Random.nextFloat() * 2 * Math.PI.toFloat()
        val speed = Random.nextFloat() * (speedMax - speedMin) + speedMin

        particle.vx = speed * cos(angle)
        particle.vy = speed * sin(angle)

        // Fizyka
        particle.ax = 0f
        particle.ay = gravity

        // Wizualne
        particle.alpha = 1f
        particle.size = Random.nextFloat() * (maxSize - minSize) + minSize
        particle.color = particleColor
        particle.lifespan = lifespan * (0.7f + Random.nextFloat() * 0.6f) // 70-130% lifespan
        particle.age = 0f
        particle.isAlive = true

        particles.add(particle)
    }

    /**
     * Pobiera cząsteczkę z puli lub tworzy nową.
     */
    private fun obtainParticle(): Particle {
        return particlePool.removeLastOrNull() ?: Particle(0f, 0f, 0f, 0f)
    }

    /**
     * Zwraca cząsteczkę do puli.
     */
    private fun recycleParticle(particle: Particle) {
        particle.isAlive = false
        if (particlePool.size < MAX_PARTICLES) {
            particlePool.add(particle)
        }
    }

    /**
     * Aktualizuje fizykę wszystkich cząsteczek.
     *
     * ## Równania (per frame):
     *
     * ```
     * dt = Δt (czas od ostatniej klatki)
     *
     * // Aktualizuj prędkość: v = v + a*dt
     * vx += ax * dt
     * vy += ay * dt
     *
     * // Aplikuj opór powietrza
     * vx *= drag
     * vy *= drag
     *
     * // Aktualizuj pozycję: x = x + v*dt
     * x += vx * dt
     * y += vy * dt
     *
     * // Aktualizuj alpha: α = 1 - age/lifespan
     * age += dt
     * alpha = 1 - age/lifespan
     * ```
     */
    private fun update() {
        val currentTime = System.nanoTime()
        val dt = ((currentTime - lastFrameTime) / 1_000_000_000f).coerceAtMost(0.1f) // max 100ms
        lastFrameTime = currentTime

        val iterator = particles.iterator()
        while (iterator.hasNext()) {
            val p = iterator.next()

            // Aktualizuj prędkość: v = v₀ + a*t (ale inkrementalnie)
            p.vx += p.ax * dt
            p.vy += p.ay * dt

            // Aplikuj opór powietrza
            p.vx *= drag
            p.vy *= drag

            // Aktualizuj pozycję: x = x + v*dt
            p.x += p.vx * dt
            p.y += p.vy * dt

            // Aktualizuj wiek i alpha
            p.age += dt
            p.alpha = 1f - (p.age / p.lifespan)

            // Zmniejsz rozmiar z wiekiem
            val ageRatio = p.age / p.lifespan
            p.size *= (1f - ageRatio * 0.02f) // Powolne kurczenie

            // Usuń martwe cząsteczki
            if (p.age >= p.lifespan || p.alpha <= 0) {
                iterator.remove()
                recycleParticle(p)
            }
        }

        invalidate()

        // Zatrzymaj animację jeśli nie ma cząsteczek
        if (particles.isEmpty()) {
            isAnimating = false
        }
    }

    /**
     * Upewnia się że animacja jest uruchomiona.
     */
    private fun ensureAnimating() {
        if (!isAnimating) {
            isAnimating = true
            lastFrameTime = System.nanoTime()
            Choreographer.getInstance().postFrameCallback(choreographerCallback)
        }
    }

    // ========================================================================
    // Drawing
    // ========================================================================

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        for (p in particles) {
            if (p.alpha <= 0) continue

            // Ustaw kolor z alpha
            val alpha = (p.alpha * 255).toInt().coerceIn(0, 255)
            paint.color = (p.color and 0x00FFFFFF) or (alpha shl 24)

            // Rysuj cząsteczkę jako koło
            canvas.drawCircle(p.x, p.y, p.size, paint)
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        Choreographer.getInstance().removeFrameCallback(choreographerCallback)
    }
}

// ============================================================================
// Star Particle Effect (wariant gwiazdkowy)
// ============================================================================

/**
 * System cząsteczek w kształcie gwiazdek.
 */
class StarParticleView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    data class StarParticle(
        var x: Float,
        var y: Float,
        var vx: Float,
        var vy: Float,
        var rotation: Float,
        var rotationSpeed: Float,
        var alpha: Float,
        var size: Float,
        var age: Float,
        var lifespan: Float,
        var color: Int
    )

    private val particles = mutableListOf<StarParticle>()
    private val starPath = Path()

    private val paint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.FILL
    }

    var particleColor: Int = 0xFFFFD700.toInt() // Gold

    init {
        // Stwórz ścieżkę gwiazdy
        createStarPath(5, 20f, 8f)
    }

    private fun createStarPath(points: Int, outerRadius: Float, innerRadius: Float) {
        starPath.reset()
        val angleStep = Math.PI.toFloat() / points

        for (i in 0 until points * 2) {
            val radius = if (i % 2 == 0) outerRadius else innerRadius
            val angle = i * angleStep - Math.PI.toFloat() / 2
            val x = radius * cos(angle)
            val y = radius * sin(angle)

            if (i == 0) {
                starPath.moveTo(x, y)
            } else {
                starPath.lineTo(x, y)
            }
        }
        starPath.close()
    }

    fun emit(x: Float, y: Float, count: Int = 2) {
        repeat(count) {
            val angle = Random.nextFloat() * 2 * Math.PI.toFloat()
            val speed = Random.nextFloat() * 100 + 50

            particles.add(StarParticle(
                x = x,
                y = y,
                vx = speed * cos(angle),
                vy = speed * sin(angle),
                rotation = Random.nextFloat() * 360,
                rotationSpeed = Random.nextFloat() * 360 - 180, // -180 do 180 stopni/s
                alpha = 1f,
                size = Random.nextFloat() * 0.5f + 0.5f, // 0.5 - 1.0 skala
                age = 0f,
                lifespan = Random.nextFloat() * 0.5f + 0.5f, // 0.5 - 1.0 s
                color = particleColor
            ))
        }
        invalidate()
    }

    private fun update(dt: Float) {
        val iterator = particles.iterator()
        while (iterator.hasNext()) {
            val p = iterator.next()

            // Fizyka
            p.vy += 150 * dt // Grawitacja
            p.x += p.vx * dt
            p.y += p.vy * dt
            p.rotation += p.rotationSpeed * dt

            // Zanikanie
            p.age += dt
            p.alpha = 1f - (p.age / p.lifespan)

            if (p.age >= p.lifespan) {
                iterator.remove()
            }
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        // Oblicz dt (prosty timing)
        update(1f / 60f)

        for (p in particles) {
            val alpha = (p.alpha * 255).toInt().coerceIn(0, 255)
            paint.color = (p.color and 0x00FFFFFF) or (alpha shl 24)

            canvas.save()
            canvas.translate(p.x, p.y)
            canvas.rotate(p.rotation)
            canvas.scale(p.size, p.size)
            canvas.drawPath(starPath, paint)
            canvas.restore()
        }

        if (particles.isNotEmpty()) {
            postInvalidateOnAnimation()
        }
    }
}
