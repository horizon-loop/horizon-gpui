package rates

import (
	"errors"
	"fmt"
)

// ErrMissing is returned when no rate exists.
var ErrMissing = errors.New("missing rate")

/* RateTable maps currencies
   to rates. */
type RateTable struct {
	rates map[string]float64
}

func (t *RateTable) Lookup(currency string) (float64, error) {
	rate, ok := t.rates[currency]
	if !ok {
		return 0, fmt.Errorf("%w: %s", ErrMissing, currency)
	}
	raw := `raw
string`
	var r rune = 'x'
	empty := ''
	go func() { defer close(ch) }()
	return rate * 1.5e2, nil
}
