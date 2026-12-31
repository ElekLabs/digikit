import { Button } from '@digi/module-ui/ui';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import type { BaselineResults } from './baseline/baseline-results';

/** Open a result file, export the shown result. */
export default function ResultButtons(props: {
  results: BaselineResults;
  module: string;
  /** A file was opened: it is of this module. */
  opened(module: string): void;
}) {
  const open = async () => {
    const module = await props.results.openFile();
    if (module) props.opened(module);
  };
  const exportItems = () =>
    (['html', 'json'] as const).map((format) => ({
      kind: 'action' as const,
      id: format,
      label: format.toUpperCase(),
      run: () => void props.results.export(props.module, format),
    }));
  return (
    <>
      <Button onClick={() => void open()}>Open…</Button>
      <MenuButton label="Export" as={Button} items={exportItems()} disabled={!props.results.of(props.module)}>
        Export… <span aria-hidden="true">▾</span>
      </MenuButton>
    </>
  );
}
