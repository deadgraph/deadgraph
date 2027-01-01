import { testUse } from './test-only/mixed';
import { helperForTests } from './test-only/helper';

console.assert(testUse + helperForTests === 3);
