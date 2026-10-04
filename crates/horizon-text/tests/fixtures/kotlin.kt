package billing.rates

import java.math.BigDecimal

/**
 * Looks up exchange rates.
 */
@JvmInline
data class RateTable(private val rates: Map<String, BigDecimal>) {
    // fails fast instead of falling back
    fun lookup(currency: String): BigDecimal? = rates[currency]

    companion object {
        const val MAX_RATES = 0x1F
        val empty = RateTable(emptyMap())
    }
}

fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    val note = """
        multi "line" ${invoice.id}
    """.trimIndent()
    val c = 'x'; val n = 1.5e3f + 42L; val unclosed = "oops
    /* block
       comment */ return ledger.record(invoice, rate, it, null, true)
}
