import test from 'node:test';
import assert from 'node:assert/strict';
import { operationArgs } from './ipc-policy.mjs';

const database = 'C:\\evidence\\cases.db';

test('maps a case snapshot to exact arguments', () => {
  assert.deepEqual(operationArgs('cases.snapshot', { caseId: 7 }, database), ['cases', 'snapshot', '7', '--database', database]);
});
test('rejects unknown operations and control characters', () => {
  assert.throws(() => operationArgs('shell.exec', { command: 'whoami' }, database), /not allowed/);
  assert.throws(() => operationArgs('image.inspect', { image: 'x\n--help' }, database), /Invalid image path/);
  assert.throws(() => operationArgs('image.inspect', { image: 'relative.img' }, database), /must be absolute/);
});
test('ignores renderer database overrides', () => {
  assert.deepEqual(operationArgs('cases.list', { database: 'C:\\attacker.db' }, database), ['cases', 'list', '--database', database]);
});
test('limits scan types and candidate size', () => {
  assert.throws(() => operationArgs('scan.run', { image: 'C:\\a', output: 'C:\\b', mediaType: 'exe' }, database), /media type/);
  assert.throws(() => operationArgs('scan.run', { image: 'C:\\a', output: 'C:\\b', mediaType: 'jpeg', maxMib: 5000 }, database), /maximum/);
  assert.deepEqual(operationArgs('scan.run', { image: 'C:\\a', output: 'C:\\b', mediaType: 'all', maxMib: 256 }, database), ['scan', 'C:\\a', '--type', 'all', '--output', 'C:\\b', '--max-mib', '256', '--database', database]);
});
test('requires explicit acquisition authorization', () => {
  assert.throws(() => operationArgs('acquire.run', { device: 'x', destination: 'd' }, database), /authorization/);
});
