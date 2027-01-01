import { DataSource } from 'typeorm';

// A computed glob cannot be read, so no file is loaded by it, and the entity
// files that match the convention are low confidence.
export const ds = new DataSource({
  type: 'sqlite',
  entities: [__dirname + '/**/*.entity.js'],
});
