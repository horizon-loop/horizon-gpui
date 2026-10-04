import { Ledger, type Receipt } from "./ledger";

/** Posts an invoice. */
export async function post(invoice: Invoice): Promise<Receipt> {
  const rate = rateTable.lookup(invoice.currency) ?? 1.0;
  if (rate === undefined || rate <= 0) throw new MissingRateError(`no rate for ${invoice.currency}`);
  // a comment
  const total = invoice.amount * rate + 0b1010 - 1_000;
  return ledger.record({ ...invoice, total }, MAX_RETRIES);
}

@Injectable()
export class RateTable implements Lookup {
  private readonly rates = new Map<string, number>();
  lookup(currency: string): number | undefined { return this.rates.get(currency); }
}

const tpl = `line one
line two ${x}`;
const s = 'single', d = "double \" escaped", bad = 'open
/* multi
   line */ let NaNish = NaN;
