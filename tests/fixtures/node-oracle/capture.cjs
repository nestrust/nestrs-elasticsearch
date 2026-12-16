'use strict';
const assert = require('node:assert/strict');
const http = require('node:http');
const {once} = require('node:events');
const {Client, errors} = require('@elastic/elasticsearch');

assert.equal(require('./node_modules/@elastic/elasticsearch/package.json').version, '8.19.1');
assert.equal(require('./node_modules/@elastic/transport/package.json').version, '8.10.1');
assert.equal(require("./node_modules/undici/package.json").version, "6.25.0");
const INDEX = 'fixture-products';
const apiKey = Buffer.from('synthetic-key:synthetic-secret').toString('base64');
const indexMapping = {properties: {name: {type: 'text'}}};
const indexSettings = {analysis: {analyzer: {fixture: {type: 'custom', tokenizer: 'standard', filter: ['lowercase']}}}};
const docs = [
  {id: 'one', name: 'Tiếng Việt'},
  {id: 'two', name: 'fixture'},
];
const operationLines = docs.flatMap(doc => [{index: {_index: INDEX, _id: doc.id}}, doc]);
const requests = [];
let exists = false;
const clients = [];
function makeClient(node, {key, username, password, requestTimeoutMs} = {}) {
  const requestTimeout = requestTimeoutMs ?? 5000;
  const auth = key ? {apiKey: key} : username && password ? {username, password} : undefined;
  const client = new Client({node, auth, requestTimeout, maxRetries: 0});
  clients.push(client);
  // Both the template default and the specific override must reach SDK transport.
  assert.equal(client.transport[require('./node_modules/@elastic/transport/lib/symbols').kRequestTimeout], requestTimeout);
  return client;
}
function json(res, status, data, withProduct = true) {
  const headers = {'content-type': 'application/json'};
  if (withProduct) headers['x-elastic-product'] = 'Elasticsearch';
  res.writeHead(status, headers);
  res.end(JSON.stringify(data));
}
const server = http.createServer(async (req, res) => {
  let body = '';
  req.setEncoding('utf8');
  for await (const chunk of req) body += chunk;
  const url = new URL(req.url, 'http://127.0.0.1');
  requests.push({
    method: req.method, path: url.pathname, query: Object.fromEntries(url.searchParams), body,
    accept: req.headers.accept ?? null, contentType: req.headers['content-type'] ?? null,
    authorization: req.headers.authorization ?? null,
    responseProduct: url.pathname !== '/no-product/_count',
  });
  const method = req.method;
  const path = url.pathname;
  if (method === 'HEAD' && path === `/${INDEX}`) {
    res.writeHead(exists ? 200 : 404, {'x-elastic-product': 'Elasticsearch'});
    return res.end();
  }
  if (method === 'PUT' && path === `/${INDEX}`) {
    exists = true;
    return json(res, 200, {acknowledged: true, shards_acknowledged: true, index: INDEX});
  }
  if (path === `/${INDEX}/_count`) return json(res, 200, {count: 2, _shards: {total: 1, successful: 1, failed: 0, skipped: 0}});
  if (path === `/${INDEX}/_search`) return json(res, 200, {took: 1, timed_out: false, hits: {total: {value: 1, relation: 'eq'}, hits: [{_id: 'one', _index: INDEX, _source: docs[0]}]}});
  if (method === 'POST' && path === '/_bulk') {
    return json(res, 200, {took: 1, errors: true, items: [
      {index: {_id: 'one', _index: INDEX, status: 201}},
      {index: {_id: 'two', _index: INDEX, status: 400, error: {type: 'mapper_parsing_exception', reason: 'synthetic item error'}}},
    ]});
  }
  if (method === 'DELETE' && path === `/${INDEX}/_doc/missing`) {
    return json(res, 404, {_id: 'missing', _index: INDEX, result: 'not_found'});
  }
  if (method === 'DELETE' && path === `/${INDEX}/_doc/other-error`) {
    return json(res, 400, {error: {type: 'illegal_argument_exception', reason: 'synthetic request error'}, status: 400});
  }
  if (path === '/timeout-fixture/_count') {
    setTimeout(() => { if (!res.destroyed) json(res, 200, {count: 0}); }, 2500);
    return;
  }
  if (path === '/no-product/_count') return json(res, 200, {count: 0}, false);
  json(res, 422, {error: 'fixture received unexpected request'});
});
async function deleteIfPresent(client, id) {
  try {
    await client.delete({index: INDEX, id});
  } catch (error) {
    if (error?.meta?.statusCode !== 404) throw error;
  }
}
(async () => {
  try {
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    const node = `http://127.0.0.1:${server.address().port}`;
    const chosenApiKey = makeClient(node, {key: apiKey, username: 'synthetic-basic-user', password: 'synthetic-basic-password'});
    assert.equal(await chosenApiKey.indices.exists({index: INDEX}), false);
    assert.equal((await chosenApiKey.indices.create({index: INDEX, mappings: indexMapping, settings: indexSettings})).acknowledged, true);
    assert.equal(await chosenApiKey.indices.exists({index: INDEX}), true);
    assert.equal((await chosenApiKey.count({index: INDEX})).count, 2);
    const searchBody = {query: {match: {name: 'Việt'}}, size: 3, sort: [{name: 'asc'}], track_total_hits: true};
    assert.equal((await chosenApiKey.search({index: INDEX, ...searchBody})).hits.hits[0]._source.name, 'Tiếng Việt');
    const bulk = await chosenApiKey.bulk({operations: operationLines, refresh: false});
    assert.equal(bulk.errors, true);
    assert.deepEqual(bulk.items.filter(item => item.index?.error).map(item => item.index._id), ['two']);
    await deleteIfPresent(chosenApiKey, 'missing');
    await assert.rejects(() => deleteIfPresent(chosenApiKey, 'other-error'), error => error.meta.statusCode === 400);

    const fallbackBasic = makeClient(node, {username: 'synthetic-basic-user', password: 'synthetic-basic-password'});
    await fallbackBasic.count({index: INDEX});
    const noAuth = makeClient(node, {username: 'incomplete-basic-user'});
    await noAuth.count({index: INDEX}).then(result => assert.equal(result.count, 2));
    const timed = makeClient(node, {requestTimeoutMs: 100});
    await assert.rejects(() => timed.count({index: 'timeout-fixture'}), errors.TimeoutError);
    const productCheck = makeClient(node);
    await assert.rejects(() => productCheck.count({index: 'no-product'}), errors.ProductNotSupportedError);

    assert.deepEqual(requests.map(({method, path}) => [method, path]), [
      ['HEAD', `/${INDEX}`], ['PUT', `/${INDEX}`], ['HEAD', `/${INDEX}`],
      ['GET', `/${INDEX}/_count`], ['POST', `/${INDEX}/_search`], ['POST', '/_bulk'],
      ['DELETE', `/${INDEX}/_doc/missing`], ['DELETE', `/${INDEX}/_doc/other-error`],
      ['GET', `/${INDEX}/_count`], ['GET', `/${INDEX}/_count`],
      ['GET', '/timeout-fixture/_count'], ['GET', '/no-product/_count'],
    ]);
    assert.equal(requests.slice(0, 8).every(request => request.authorization === `ApiKey ${apiKey}`), true);
    assert.equal(requests[8].authorization, 'Basic ' + Buffer.from('synthetic-basic-user:synthetic-basic-password').toString('base64'));
    assert.equal(requests[9].authorization, null);
    assert.deepEqual(JSON.parse(requests[1].body), {mappings: indexMapping, settings: indexSettings});
    assert.deepEqual(JSON.parse(requests[4].body), searchBody);
    assert.deepEqual(requests[5].query, {refresh: 'false'});
    assert.equal(requests[5].body, operationLines.map(line => JSON.stringify(line)).join('\n') + '\n');
    assert.equal(requests[1].contentType, 'application/vnd.elasticsearch+json; compatible-with=8');
    assert.equal(requests[4].contentType, 'application/vnd.elasticsearch+json; compatible-with=8');
    assert.equal(requests[5].contentType, 'application/vnd.elasticsearch+x-ndjson; compatible-with=8');
    assert.equal(requests.every(request => request.accept === (request.contentType ? "application/vnd.elasticsearch+json; compatible-with=8" : "application/vnd.elasticsearch+json; compatible-with=8,text/plain")), true);
    console.log(JSON.stringify({
      versions: {node: process.version, client: '8.19.1', transport: '8.10.1', undici: '6.25.0'},
      timeoutMs: {default: 5000, overridden: 100},
      responses: {bulkErrorIds: ['two'], ignoredDelete: 404, propagatedDelete: 400, withoutProduct: 'ProductNotSupportedError'},
      requests: requests.map(request => ({...request, authorization: request.authorization?.split(' ')[0] ?? null})),
    }, null, 2));
  } finally {
    await Promise.all(clients.map(client => client.close()));
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
