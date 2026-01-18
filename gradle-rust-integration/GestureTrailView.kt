// ============================================================================
// GestureTrailView.kt - Widok rysujący wygładzone ślady gestów
// ============================================================================
//
// Ten widok pobiera wygładzone punkty z Rust (filtr Kalmana)
// i renderuje je jako płynne ścieżki na Canvas.
//
// MVP - Minimum Viable Product dla wizualnego feedbacku gestów.
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.graphics.*
import android.util.AttributeSet
import android.view.View
import kotlin.math.max
import kotlin.math.min

/**
 * View do renderowania wygładzonych śladów gestów.
 *
 * ## Przepływ danych
 *
 * ```
 * Rust (Kalman smoothed) → getSmoothedPoints() → GestureTrailView.onDraw()
 * ```
 *
 * ## Użycie
 *
 * ```xml
 * <org.florisboard.libnative.GestureTrailView
 *     android:id="@+id/trailView"
 *     android:layout_width="match_parent"
 *     android:layout_height="match_parent" />
 * ```
 *
 * ```kotlin
 * // W pętli renderowania (np. Choreographer callback)
 * trailView.invalidate()
 * ```
 */
class GestureTrailView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    companion object {
        private const val TAG = "GestureTrailView"
        
        // Domyślne kolory dla palców
        private val FINGER_COLORS = intArrayOf(
            0xFFFF5722.toInt(), // Palec 0: Deep Orange
            0xFF2196F3.toInt(), // Palec 1: Blue
        )
        
        // Gradient fade dla końcówki śladu
        private const val TRAIL_FADE_LENGTH = 50
    }

    // ========================================================================
    // Paint configuration
    // ========================================================================

    private val trailPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 12f
    }

    private val glowPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 24f
        maskFilter = BlurMaskFilter(12f, BlurMaskFilter.Blur.NORMAL)
    }

    private val dotPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.FILL
    }

    // ========================================================================
    // Configuration
    // ========================================================================

    /** Grubość głównej linii */
    var strokeWidth: Float = 12f
        set(value) {
            field = value
            trailPaint.strokeWidth = value
            glowPaint.strokeWidth = value * 2
        }

    /** Czy rysować poświatę (glow) */
    var drawGlow: Boolean = true

    /** Czy rysować kropkę na końcu śladu */
    var drawEndDot: Boolean = true

    /** Promień kropki końcowej */
    var dotRadius: Float = 8f

    /** Kolory dla poszczególnych palców */
    var fingerColors: IntArray = FINGER_COLORS.copyOf()

    // ========================================================================
    // Path caching
    // ========================================================================

    private val paths = mutableMapOf<Int, Path>()
    private val lastPoints = mutableMapOf<Int, PointF>()

    // ========================================================================
    // Drawing
    // ========================================================================

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        // Pobierz wygładzone punkty z Rust dla obu palców
        for (fingerId in 0..1) {
            val points = NativeTrail.getSmoothedPoints(fingerId)
            
            if (points.size >= 4) { // Minimum 2 punkty (x,y pary)
                drawTrail(canvas, fingerId, points)
            }
        }
    }

    /**
     * Rysuje ślad dla jednego palca.
     *
     * @param canvas Canvas do rysowania
     * @param fingerId ID palca (0 lub 1)
     * @param points Tablica punktów [x0, y0, x1, y1, ...]
     */
    private fun drawTrail(canvas: Canvas, fingerId: Int, points: FloatArray) {
        val color = fingerColors.getOrElse(fingerId) { FINGER_COLORS[0] }
        val pointCount = points.size / 2

        if (pointCount < 2) return

        // Utwórz lub zresetuj ścieżkę
        val path = paths.getOrPut(fingerId) { Path() }
        path.reset()

        // Rozpocznij ścieżkę od pierwszego punktu
        path.moveTo(points[0], points[1])

        // Dodaj resztę punktów
        // Używamy quadTo dla gładszych krzywych między punktami
        for (i in 1 until pointCount) {
            val x = points[i * 2]
            val y = points[i * 2 + 1]

            if (i < pointCount - 1) {
                // Punkt kontrolny = bieżący punkt
                // Punkt końcowy = średnia między bieżącym a następnym
                val nextX = points[(i + 1) * 2]
                val nextY = points[(i + 1) * 2 + 1]
                path.quadTo(x, y, (x + nextX) / 2, (y + nextY) / 2)
            } else {
                // Ostatni punkt
                path.lineTo(x, y)
            }
        }

        // Rysuj poświatę (pod spodem)
        if (drawGlow) {
            glowPaint.color = (color and 0x00FFFFFF) or 0x40000000 // 25% alpha
            canvas.drawPath(path, glowPaint)
        }

        // Rysuj główną linię
        trailPaint.color = color
        canvas.drawPath(path, trailPaint)

        // Rysuj kropkę na końcu
        if (drawEndDot && pointCount >= 1) {
            val endX = points[(pointCount - 1) * 2]
            val endY = points[(pointCount - 1) * 2 + 1]
            
            dotPaint.color = color
            canvas.drawCircle(endX, endY, dotRadius, dotPaint)
            
            // Zapisz ostatni punkt
            lastPoints.getOrPut(fingerId) { PointF() }.set(endX, endY)
        }
    }

    /**
     * Czyści wszystkie ścieżki.
     */
    fun clearTrails() {
        paths.clear()
        lastPoints.clear()
        invalidate()
    }

    /**
     * Sprawdza czy są aktywne ślady do rysowania.
     */
    fun hasActiveTrails(): Boolean {
        for (fingerId in 0..1) {
            val points = NativeTrail.getSmoothedPoints(fingerId)
            if (points.size >= 4) return true
        }
        return false
    }
}

// ============================================================================
// GestureTrailView z gradientem (opcjonalna wersja premium)
// ============================================================================

/**
 * Rozszerzona wersja z gradientowym fading na końcu śladu.
 */
class GradientTrailView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    private val trailPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 14f
    }

    private val segmentPath = Path()

    var trailColor: Int = 0xFFFF5722.toInt()
    var fadeLength: Int = 30 // Liczba ostatnich punktów do fading

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        for (fingerId in 0..1) {
            val points = NativeTrail.getSmoothedPoints(fingerId)
            if (points.size >= 4) {
                drawGradientTrail(canvas, fingerId, points)
            }
        }
    }

    /**
     * Rysuje ślad z gradientowym fading.
     *
     * Nowsze segmenty są bardziej widoczne, starsze zanikają.
     */
    private fun drawGradientTrail(canvas: Canvas, fingerId: Int, points: FloatArray) {
        val pointCount = points.size / 2
        if (pointCount < 2) return

        val baseColor = if (fingerId == 0) 0xFFFF5722.toInt() else 0xFF2196F3.toInt()

        // Rysuj każdy segment z osobną alpha
        for (i in 0 until pointCount - 1) {
            val x1 = points[i * 2]
            val y1 = points[i * 2 + 1]
            val x2 = points[(i + 1) * 2]
            val y2 = points[(i + 1) * 2 + 1]

            // Oblicz alpha na podstawie pozycji w ścieżce
            val progress = i.toFloat() / (pointCount - 1)
            val alpha = (progress * 255).toInt().coerceIn(50, 255)

            // Ustaw kolor z alpha
            trailPaint.color = (baseColor and 0x00FFFFFF) or (alpha shl 24)

            // Grubość też może się zmieniać
            trailPaint.strokeWidth = 8f + progress * 8f

            segmentPath.reset()
            segmentPath.moveTo(x1, y1)
            segmentPath.lineTo(x2, y2)

            canvas.drawPath(segmentPath, trailPaint)
        }

        // Rysuj dużą kropkę na końcu
        val endX = points[(pointCount - 1) * 2]
        val endY = points[(pointCount - 1) * 2 + 1]
        trailPaint.style = Paint.Style.FILL
        trailPaint.color = baseColor
        canvas.drawCircle(endX, endY, 10f, trailPaint)
        trailPaint.style = Paint.Style.STROKE
    }

    fun clearTrails() {
        invalidate()
    }
}

// ============================================================================
// JNI Bindings
// ============================================================================

/**
 * Native bindings do pobierania wygładzonych punktów z Rust.
 */
object NativeTrail {

    init {
        System.loadLibrary("fl_native")
    }

    /**
     * Pobiera wygładzone punkty dla danego palca.
     *
     * Punkty są wygładzone przez filtr Kalmana po stronie Rust.
     *
     * @param fingerId ID palca (0 lub 1)
     * @return Tablica float [x0, y0, x1, y1, ...] lub pusta tablica
     */
    @JvmStatic
    external fun getSmoothedPoints(fingerId: Int): FloatArray

    /**
     * Czyści bufor punktów dla danego palca.
     */
    @JvmStatic
    external fun clearPoints(fingerId: Int)

    /**
     * Sprawdza czy palec jest aktywny (dotyka ekranu).
     */
    @JvmStatic
    external fun isFingerActive(fingerId: Int): Boolean
}
