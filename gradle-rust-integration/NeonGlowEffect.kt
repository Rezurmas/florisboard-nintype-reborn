// ============================================================================
// NeonGlowEffect.kt - Efekt neonowej rury z AGSL shaderem
// ============================================================================
//
// TEN PLIK ZAWIERA:
// 1. AGSL shader dla efektu neon glow (Android 13+)
// 2. Fallback z RenderEffect.createBlurEffect (Android 12+)
// 3. Fallback z BlurMaskFilter (API < 31)
//
// Efekt: jasny środek, rozmycie na brzegach (jak neonowa rura)
//
// ============================================================================

package org.florisboard.libnative

import android.content.Context
import android.graphics.*
import android.os.Build
import android.util.AttributeSet
import android.view.View
import androidx.annotation.RequiresApi

/**
 * View z efektem neonowego glow używający AGSL shader.
 *
 * ## Efekt "Neon Tube"
 *
 * ```
 *    ░░▒▒▓▓██████▓▓▒▒░░
 *    ↑         ↑
 *    blur    bright
 *    edge    center
 * ```
 *
 * ## Wymagania
 *
 * - AGSL: Android 13+ (API 33)
 * - RenderEffect: Android 12+ (API 31)
 * - BlurMaskFilter: Wszystkie wersje (software rendering)
 */
class NeonGlowPathView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    companion object {
        // =====================================================================
        // AGSL Shader - Neon Glow Effect (Android 13+)
        // =====================================================================
        //
        // AGSL = Android Graphics Shading Language
        // Bazuje na GLSL ES 3.0 ale z modyfikacjami dla Androida.
        //
        // Kluczowe różnice od GLSL:
        // - `half4` zamiast `vec4` dla lepszej wydajności
        // - `shader` zamiast `sampler2D`
        // - Brak main(), używamy funkcji z prefiksem
        //
        private const val NEON_GLOW_AGSL = """
            // Parametry uniformów
            uniform float2 resolution;     // Rozmiar widoku
            uniform float time;            // Czas dla animacji
            uniform half4 glowColor;       // Kolor neon (RGB + alpha)
            uniform float glowIntensity;   // Intensywność glow (0-2)
            uniform float glowRadius;      // Promień rozmycia
            
            // Shader źródłowy (narysowany trail)
            uniform shader sourceImage;

            // Funkcja Gaussa dla rozmycia
            half gaussian(float x, float sigma) {
                return exp(-0.5 * (x * x) / (sigma * sigma));
            }

            // Główna funkcja shadera
            half4 main(float2 fragCoord) {
                // Pobierz oryginalny piksel
                half4 sourceColor = sourceImage.eval(fragCoord);
                
                // Jeśli piksel jest przezroczysty, sprawdź czy jest blisko linii
                if (sourceColor.a < 0.01) {
                    // Sampling w około dla efektu glow
                    half4 glow = half4(0.0, 0.0, 0.0, 0.0);
                    float sigma = glowRadius / 3.0;
                    float totalWeight = 0.0;
                    
                    // 9x9 kernel blur
                    for (int x = -4; x <= 4; x++) {
                        for (int y = -4; y <= 4; y++) {
                            float2 offset = float2(float(x), float(y)) * (glowRadius / 4.0);
                            half4 sample = sourceImage.eval(fragCoord + offset);
                            
                            float dist = length(offset);
                            float weight = gaussian(dist, sigma);
                            
                            glow += sample * weight;
                            totalWeight += weight;
                        }
                    }
                    
                    glow /= totalWeight;
                    
                    // Aplikuj kolor neon i intensywność
                    return half4(
                        glowColor.rgb * glow.a * glowIntensity,
                        glow.a * glowIntensity * 0.5
                    );
                }
                
                // Dla pikseli linii - rozjaśnij środek
                // Środek jest jaśniejszy niż brzegi (efekt neon tube)
                half4 brightCenter = half4(
                    glowColor.rgb * 1.5,
                    sourceColor.a
                );
                
                return brightCenter;
            }
        """

        // =====================================================================
        // GLSL ES Fragment Shader (dla SurfaceView/OpenGL)
        // =====================================================================
        //
        // Jeśli używasz SurfaceView z OpenGL, użyj tego shadera.
        //
        private const val NEON_GLOW_GLSL = """
            #version 300 es
            precision mediump float;
            
            uniform sampler2D uTexture;
            uniform vec2 uResolution;
            uniform float uTime;
            uniform vec4 uGlowColor;
            uniform float uGlowIntensity;
            uniform float uGlowRadius;
            
            in vec2 vTexCoord;
            out vec4 fragColor;
            
            float gaussian(float x, float sigma) {
                return exp(-0.5 * (x * x) / (sigma * sigma));
            }
            
            void main() {
                vec4 sourceColor = texture(uTexture, vTexCoord);
                
                if (sourceColor.a < 0.01) {
                    // Glow blur
                    vec4 glow = vec4(0.0);
                    float sigma = uGlowRadius / 3.0;
                    float totalWeight = 0.0;
                    
                    vec2 texelSize = 1.0 / uResolution;
                    
                    for (int x = -4; x <= 4; x++) {
                        for (int y = -4; y <= 4; y++) {
                            vec2 offset = vec2(float(x), float(y)) * texelSize * uGlowRadius;
                            vec4 sample = texture(uTexture, vTexCoord + offset);
                            
                            float dist = length(vec2(float(x), float(y)));
                            float weight = gaussian(dist, sigma * 3.0);
                            
                            glow += sample * weight;
                            totalWeight += weight;
                        }
                    }
                    
                    glow /= totalWeight;
                    fragColor = vec4(uGlowColor.rgb * glow.a * uGlowIntensity, glow.a * 0.5);
                } else {
                    // Bright center
                    fragColor = vec4(uGlowColor.rgb * 1.5, sourceColor.a);
                }
            }
        """
    }

    // ========================================================================
    // Paint configurations
    // ========================================================================

    // Główna linia (jasny środek)
    private val corePaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 6f
        color = Color.WHITE // Jasny środek
    }

    // Warstwa glow (zewnętrzna poświata)
    private val glowPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 24f
    }

    // Warstwa outer glow (druga warstwa poświaty)
    private val outerGlowPaint = Paint().apply {
        isAntiAlias = true
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = 40f
    }

    // ========================================================================
    // Configuration
    // ========================================================================

    /** Kolor neon */
    var neonColor: Int = 0xFFFF5722.toInt()
        set(value) {
            field = value
            updatePaints()
        }

    /** Intensywność glow (0.5 - 2.0) */
    var glowIntensity: Float = 1.2f

    /** Promień zewnętrznego blur */
    var glowRadius: Float = 20f
        set(value) {
            field = value
            updateBlurMaskFilter()
        }

    // Ścieżka do rysowania
    private val path = Path()
    
    // Bitmap do RenderEffect (Android 12+)
    private var effectBitmap: Bitmap? = null
    private var effectCanvas: Canvas? = null

    init {
        // Wyłącz hardware acceleration dla BlurMaskFilter
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            setLayerType(LAYER_TYPE_SOFTWARE, null)
        }
        updatePaints()
    }

    private fun updatePaints() {
        // Outer glow - najbardziej przezroczysty
        outerGlowPaint.color = (neonColor and 0x00FFFFFF) or 0x20000000 // 12% alpha
        outerGlowPaint.maskFilter = BlurMaskFilter(glowRadius * 2, BlurMaskFilter.Blur.NORMAL)

        // Inner glow - bardziej widoczny
        glowPaint.color = (neonColor and 0x00FFFFFF) or 0x60000000 // 37% alpha
        glowPaint.maskFilter = BlurMaskFilter(glowRadius, BlurMaskFilter.Blur.NORMAL)

        // Core - biały środek z odcieniem koloru
        val r = Color.red(neonColor)
        val g = Color.green(neonColor)
        val b = Color.blue(neonColor)
        corePaint.color = Color.rgb(
            (r + 255) / 2,
            (g + 255) / 2,
            (b + 255) / 2
        )
    }

    private fun updateBlurMaskFilter() {
        outerGlowPaint.maskFilter = BlurMaskFilter(glowRadius * 2, BlurMaskFilter.Blur.NORMAL)
        glowPaint.maskFilter = BlurMaskFilter(glowRadius, BlurMaskFilter.Blur.NORMAL)
    }

    /**
     * Ustawia punkty do rysowania.
     */
    fun setPoints(points: FloatArray) {
        path.reset()
        if (points.size >= 4) {
            path.moveTo(points[0], points[1])
            for (i in 1 until points.size / 2) {
                path.lineTo(points[i * 2], points[i * 2 + 1])
            }
        }
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        if (path.isEmpty) return

        // Rysuj 3 warstwy dla efektu neon tube:
        // 1. Zewnętrzny blur (najsłabszy)
        canvas.drawPath(path, outerGlowPaint)

        // 2. Wewnętrzny blur (średni)
        canvas.drawPath(path, glowPaint)

        // 3. Jasny rdzeń (najjaśniejszy)
        canvas.drawPath(path, corePaint)
    }

    /**
     * Czyści ścieżkę.
     */
    fun clear() {
        path.reset()
        invalidate()
    }
}

// ============================================================================
// RenderEffect Approach (Android 12+)
// ============================================================================

/**
 * Klasa helperowa do aplikowania efektu glow na dowolny View.
 *
 * Android 12+ pozwala na użycie RenderEffect dla bardziej wydajnego blur.
 *
 * ## Użycie
 *
 * ```kotlin
 * if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
 *     GlowEffectHelper.applyNeonGlow(targetView, Color.MAGENTA, 25f)
 * }
 * ```
 */
object GlowEffectHelper {

    /**
     * Aplikuje efekt neon glow na View używając RenderEffect.
     *
     * @param view View na który aplikujemy efekt
     * @param color Kolor neon
     * @param radius Promień blur
     */
    @RequiresApi(Build.VERSION_CODES.S)
    fun applyNeonGlow(view: View, color: Int, radius: Float) {
        // Tworzymy blur effect
        val blurEffect = RenderEffect.createBlurEffect(
            radius,
            radius,
            Shader.TileMode.CLAMP
        )

        // Tworzymy color filter dla neonowego koloru
        val colorMatrix = ColorMatrix().apply {
            // Konwertuj na grayscale i aplikuj kolor
            val r = Color.red(color) / 255f
            val g = Color.green(color) / 255f
            val b = Color.blue(color) / 255f

            set(floatArrayOf(
                r, 0f, 0f, 0f, 50f,  // Red
                0f, g, 0f, 0f, 50f,  // Green
                0f, 0f, b, 0f, 50f,  // Blue
                0f, 0f, 0f, 1.5f, 0f // Alpha (zwiększona dla glow)
            ))
        }

        val colorEffect = RenderEffect.createColorFilterEffect(
            ColorMatrixColorFilter(colorMatrix)
        )

        // Łączymy efekty: blur → color
        val chainedEffect = RenderEffect.createChainEffect(
            colorEffect,
            blurEffect
        )

        view.setRenderEffect(chainedEffect)
    }

    /**
     * Usuwa efekt z View.
     */
    @RequiresApi(Build.VERSION_CODES.S)
    fun removeEffect(view: View) {
        view.setRenderEffect(null)
    }

    /**
     * Tworzy wielowarstwowy efekt neon z osobnym View dla glow.
     *
     * Najlepsza jakość: rysuj ścieżkę na osobnym View z blur,
     * a potem rysuj ostrą ścieżkę na wierzchu.
     */
    @RequiresApi(Build.VERSION_CODES.S)
    fun createLayeredGlowEffect(
        glowLayer: View,
        coreLayer: View,
        color: Int,
        blurRadius: Float
    ) {
        // Warstwa glow - mocno rozmyta
        val blurEffect = RenderEffect.createBlurEffect(
            blurRadius,
            blurRadius,
            Shader.TileMode.CLAMP
        )
        glowLayer.setRenderEffect(blurEffect)

        // Warstwa core - bez efektów (ostra)
        coreLayer.setRenderEffect(null)
    }
}

// ============================================================================
// AGSL RuntimeShader (Android 13+)
// ============================================================================

/**
 * Klasa do tworzenia niestandardowych shaderów AGSL.
 *
 * AGSL (Android Graphics Shading Language) pozwala na pisanie
 * niestandardowych efektów graficznych działających na GPU.
 *
 * ## Wymagania
 * - Android 13+ (API 33)
 * - Hardware acceleration (domyślnie włączone)
 */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
object AGSLShaderFactory {

    /**
     * Prosty AGSL shader dla neon glow.
     */
    private const val SIMPLE_NEON_AGSL = """
        uniform float2 resolution;
        uniform half4 glowColor;
        uniform float intensity;
        uniform shader inputShader;
        
        half4 main(float2 fragCoord) {
            half4 source = inputShader.eval(fragCoord);
            
            // Dodaj glow do jasnych pikseli
            if (source.a > 0.1) {
                // Rozjaśnij środek
                return half4(
                    mix(source.rgb, glowColor.rgb, 0.5) * intensity,
                    source.a
                );
            }
            
            return source;
        }
    """

    /**
     * Tworzy RuntimeShader z efektem neon.
     */
    fun createNeonShader(): android.graphics.RuntimeShader {
        return android.graphics.RuntimeShader(SIMPLE_NEON_AGSL)
    }

    /**
     * Aplikuje shader do Paint.
     */
    fun applyToPath(
        canvas: Canvas,
        path: Path,
        shader: android.graphics.RuntimeShader,
        color: Int,
        intensity: Float
    ) {
        shader.setFloatUniform("resolution", canvas.width.toFloat(), canvas.height.toFloat())
        shader.setColorUniform("glowColor", color)
        shader.setFloatUniform("intensity", intensity)

        val paint = Paint().apply {
            isAntiAlias = true
            style = Paint.Style.STROKE
            strokeWidth = 10f
            this.shader = shader
        }

        canvas.drawPath(path, paint)
    }
}
