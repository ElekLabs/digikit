import './startup/startup-mark';
import { mountWorkbench } from './startup/mount-workbench';
import { createWorkbenchEnvironment } from './startup/workbench-environment';

mountWorkbench(createWorkbenchEnvironment);
