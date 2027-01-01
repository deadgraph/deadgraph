import { DataSource } from 'typeorm';

// A fixed glob: the matching entity file is loaded, so it is alive.
export const buildDataSource = new DataSource({
  type: 'postgres',
  entities: ['src/entities/user*.entity.ts'],
  migrations: ['src/migrations/*.ts'],
});
