import { Button } from "../actions/Button";

/** The deploy card. */
export function DeployCard({ title, onRun }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <Card className="hz-card" onClick={() => setOpen(!open)}>
      <Text.Title size={16}>{title}</Text.Title>
      <Button variant="primary" onClick={onRun}>Run</Button>
    </Card>
  );
}
