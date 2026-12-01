import { mountWorkbench } from './mount-workbench';
import { createWorkbenchEnvironment } from './workbench-environment';

void createWorkbenchEnvironment().then(({ host, apps, options }) => mountWorkbench(host, apps, options));
